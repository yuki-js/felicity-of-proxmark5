//! Serializable card profile for the standalone emulator.
//!
//! `postcard` encodes the profile for flash storage. The stored form adds a
//! magic, a format version, a length, and a CRC so a torn or stale sector is
//! rejected before the profile is used.

use serde::{Deserialize, Serialize};

use crate::crc::crc16_xmodem;

/// Number of services in a profile.
pub const MAX_SERVICES: usize = 8;
/// Number of blocks per service.
pub const MAX_BLOCKS: usize = 8;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;
/// Current profile format version.
pub const PROFILE_VERSION: u8 = 1;
/// Magic for the stored profile envelope.
pub const PROFILE_MAGIC: [u8; 2] = *b"PF";

/// One service and its block data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceProfile {
    /// Service code.
    pub code: u16,
    /// True for read-only access.
    pub read_only: bool,
    /// Number of valid blocks.
    pub block_count: u8,
    /// Block data. Only the first `block_count` entries are used.
    pub blocks: [[u8; BLOCK_SIZE]; MAX_BLOCKS],
}

impl Default for ServiceProfile {
    fn default() -> Self {
        Self {
            code: 0,
            read_only: true,
            block_count: 0,
            blocks: [[0; BLOCK_SIZE]; MAX_BLOCKS],
        }
    }
}

/// Card profile stored in flash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardProfile {
    /// Format version.
    pub version: u8,
    /// IDm.
    pub idm: [u8; 8],
    /// PMm.
    pub pmm: [u8; 8],
    /// System code.
    pub system_code: u16,
    /// Slot-0 offset in SSC ticks.
    pub slot_offset: i16,
    /// BOOST PWM low-count.
    pub pwm: u16,
    /// Number of valid services.
    pub service_count: u8,
    /// Services. Only the first `service_count` entries are used.
    pub services: [ServiceProfile; MAX_SERVICES],
}

impl Default for CardProfile {
    fn default() -> Self {
        Self::target()
    }
}

impl CardProfile {
    /// Builds the fixed target profile used by the current emulator.
    pub fn target() -> Self {
        let mut profile = Self {
            version: PROFILE_VERSION,
            idm: crate::target::TARGET_IDM,
            pmm: crate::target::TARGET_PMM,
            system_code: crate::target::TARGET_SYSTEM_CODE,
            slot_offset: 0,
            pwm: 0x0400,
            service_count: 2,
            services: [ServiceProfile::default(); MAX_SERVICES],
        };
        profile.services[0] = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_ONLY,
            read_only: true,
            block_count: crate::target::TARGET_READ_ONLY_BLOCK_COUNT as u8,
            blocks: copy_blocks(&crate::target::TARGET_READ_ONLY_BLOCKS),
        };
        profile.services[1] = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_WRITE,
            read_only: false,
            block_count: crate::target::TARGET_READ_WRITE_BLOCK_COUNT as u8,
            blocks: copy_blocks(&crate::target::TARGET_READ_WRITE_BLOCKS),
        };
        profile
    }

    /// Encodes the profile with `postcard`.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, postcard::Error> {
        postcard::to_slice(self, out).map(|slice| slice.len())
    }

    /// Decodes a profile written by [`encode`](Self::encode).
    pub fn decode(data: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(data)
    }
}

/// Errors from the stored profile envelope.
#[derive(Debug)]
pub enum StoreError {
    /// The input is shorter than the header or the declared length.
    TooShort,
    /// The magic does not match.
    BadMagic,
    /// The format version is not supported.
    BadVersion(u8),
    /// The CRC does not match.
    BadCrc {
        /// CRC read from the envelope.
        got: u16,
        /// CRC computed over the envelope.
        want: u16,
    },
    /// `postcard` could not encode or decode the profile.
    Postcard(postcard::Error),
}

/// Encodes a profile with the magic, version, length, and CRC.
pub fn encode_stored(profile: &CardProfile, out: &mut [u8]) -> Result<usize, StoreError> {
    const HEADER: usize = 5;
    if out.len() < HEADER + 2 {
        return Err(StoreError::TooShort);
    }

    let len = profile
        .encode(&mut out[HEADER..])
        .map_err(StoreError::Postcard)?;
    if len > u16::MAX as usize {
        return Err(StoreError::TooShort);
    }

    let total = HEADER + len + 2;
    if total > out.len() {
        return Err(StoreError::TooShort);
    }

    out[0] = PROFILE_MAGIC[0];
    out[1] = PROFILE_MAGIC[1];
    out[2] = PROFILE_VERSION;
    out[3..5].copy_from_slice(&(len as u16).to_le_bytes());
    let crc = crc16_xmodem(&out[..HEADER + len]);
    out[HEADER + len..total].copy_from_slice(&crc.to_le_bytes());
    Ok(total)
}

/// Decodes a profile written by [`encode_stored`].
pub fn decode_stored(data: &[u8]) -> Result<CardProfile, StoreError> {
    const HEADER: usize = 5;
    if data.len() < HEADER + 2 {
        return Err(StoreError::TooShort);
    }
    if data[0] != PROFILE_MAGIC[0] || data[1] != PROFILE_MAGIC[1] {
        return Err(StoreError::BadMagic);
    }
    if data[2] != PROFILE_VERSION {
        return Err(StoreError::BadVersion(data[2]));
    }

    let len = u16::from_le_bytes([data[3], data[4]]) as usize;
    let total = HEADER + len + 2;
    if data.len() < total {
        return Err(StoreError::TooShort);
    }

    let want = crc16_xmodem(&data[..HEADER + len]);
    let got = u16::from_le_bytes([data[HEADER + len], data[HEADER + len + 1]]);
    if got != want {
        return Err(StoreError::BadCrc { got, want });
    }

    let profile = CardProfile::decode(&data[HEADER..HEADER + len]).map_err(StoreError::Postcard)?;
    if profile.version != PROFILE_VERSION {
        return Err(StoreError::BadVersion(profile.version));
    }
    Ok(profile)
}

fn copy_blocks<const N: usize>(
    source: &[[u8; BLOCK_SIZE]; N],
) -> [[u8; BLOCK_SIZE]; MAX_BLOCKS] {
    let mut blocks = [[0; BLOCK_SIZE]; MAX_BLOCKS];
    let count = N.min(MAX_BLOCKS);
    blocks[..count].copy_from_slice(&source[..count]);
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_profile_round_trips() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 2048];
        let len = profile.encode(&mut buffer).unwrap();
        let decoded = CardProfile::decode(&buffer[..len]).unwrap();
        assert_eq!(decoded, profile);
    }

    #[test]
    fn stored_profile_round_trips() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 2048];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        let decoded = decode_stored(&buffer[..len]).unwrap();
        assert_eq!(decoded, profile);
    }

    #[test]
    fn stored_profile_rejects_bad_magic() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 2048];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        buffer[0] = 0;
        assert!(matches!(
            decode_stored(&buffer[..len]),
            Err(StoreError::BadMagic)
        ));
    }

    #[test]
    fn stored_profile_rejects_bad_crc() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 2048];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        buffer[len - 1] ^= 0xff;
        assert!(matches!(
            decode_stored(&buffer[..len]),
            Err(StoreError::BadCrc { .. })
        ));
    }

    #[test]
    fn stored_profile_rejects_truncated() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 2048];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        assert!(matches!(
            decode_stored(&buffer[..len - 1]),
            Err(StoreError::TooShort)
        ));
    }
}
