//! Serializable card profile for the standalone emulator.
//!
//! The profile holds every System, Area, Service, and readable Block that the
//! emulator should answer. `postcard` encodes it for flash storage; the stored
//! form adds a magic, a format version, a length, and a CRC so a torn or stale
//! sector is rejected before the profile is used.

use heapless::Vec;
use serde::{Deserialize, Serialize};

use crate::crc::crc16_xmodem;

/// Number of Systems in a profile.
pub const MAX_SYSTEMS: usize = 2;
/// Number of Areas in a System.
pub const MAX_AREAS: usize = 24;
/// Number of Services in a System.
pub const MAX_SERVICES: usize = 24;
/// Number of Blocks in a Service.
pub const MAX_BLOCKS: usize = 16;
/// Block size in bytes.
pub const BLOCK_SIZE: usize = 16;
/// Current profile format version.
pub const PROFILE_VERSION: u8 = 2;
/// Magic for the stored profile envelope.
pub const PROFILE_MAGIC: [u8; 2] = *b"PF";

/// One Area and the inclusive end of the Service Code range it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaProfile {
    /// Area Code, including its Area Attribute bits.
    pub code: u16,
    /// Inclusive upper bound of the Area's Service Code range.
    pub end_service_code: u16,
    /// DES area key (all-zero means unset).
    #[serde(default)]
    pub key: [u8; 8],
}

/// One Service, its raw attribute, key version, and readable Blocks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceProfile {
    /// Service Code, including its Service Attribute bits.
    pub code: u16,
    /// Raw six-bit Service Attribute.
    pub attribute: u8,
    /// Key Version reported by Request Service.
    pub key_version: u16,
    /// Readable Blocks. The index is the Block number.
    pub blocks: Vec<[u8; BLOCK_SIZE], MAX_BLOCKS>,
    /// DES service key (all-zero means unset).
    #[serde(default)]
    pub key: [u8; 8],
}

impl ServiceProfile {
    /// True when the Service Attribute says the Service needs a key.
    pub fn requires_key(&self) -> bool {
        self.attribute & 0x01 == 0
    }
}

/// One System and its Areas and Services.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProfile {
    /// System Code.
    pub code: u16,
    /// Areas in the System.
    pub areas: Vec<AreaProfile, MAX_AREAS>,
    /// Services in the System.
    pub services: Vec<ServiceProfile, MAX_SERVICES>,
    /// DES system key.
    #[serde(default)]
    pub system_key: [u8; 8],
    /// Issuer ID (IDi) used by Authentication2.
    #[serde(default)]
    pub idi: [u8; 8],
    /// Issuer parameter (PMi) used by Authentication2.
    #[serde(default)]
    pub pmi: [u8; 8],
}

impl SystemProfile {
    /// Looks up a Service by its full Service Code.
    pub fn service(&self, code: u16) -> Option<&ServiceProfile> {
        self.services.iter().find(|service| service.code == code)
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
    /// Slot-0 offset in SSC ticks.
    pub slot_offset: i16,
    /// BOOST PWM low-count.
    pub pwm: u16,
    /// Systems in the card.
    pub systems: Vec<SystemProfile, MAX_SYSTEMS>,
}

impl CardProfile {
    /// Builds the fixed target profile used by the library tests.
    #[cfg(test)]
    pub fn target() -> Self {
        let mut system = SystemProfile {
            code: crate::target::TARGET_SYSTEM_CODE,
            areas: Vec::new(),
            services: Vec::new(),
            system_key: [0; 8],
            idi: [0; 8],
            pmi: [0; 8],
        };
        let _ = system.areas.push(AreaProfile {
            code: 0x0000,
            end_service_code: 0xFFFE,
            key: [0; 8],
        });

        let mut read_only = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_ONLY,
            attribute: 0x0B,
            key_version: 0x0000,
            blocks: Vec::new(),
            key: [0; 8],
        };
        for block in crate::target::TARGET_READ_ONLY_BLOCKS {
            let _ = read_only.blocks.push(block);
        }
        let _ = system.services.push(read_only);

        let mut read_write = ServiceProfile {
            code: crate::target::TARGET_SERVICE_READ_WRITE,
            attribute: 0x09,
            key_version: 0x0000,
            blocks: Vec::new(),
            key: [0; 8],
        };
        for block in crate::target::TARGET_READ_WRITE_BLOCKS {
            let _ = read_write.blocks.push(block);
        }
        let _ = system.services.push(read_write);

        let mut systems = Vec::new();
        let _ = systems.push(system);
        Self {
            version: PROFILE_VERSION,
            idm: crate::target::TARGET_IDM,
            pmm: crate::target::TARGET_PMM,
            slot_offset: 0,
            pwm: 0x0400,
            systems,
        }
    }

    /// Looks up a System by its System Code.
    pub fn system(&self, code: u16) -> Option<&SystemProfile> {
        self.systems.iter().find(|system| system.code == code)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_profile_round_trips() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 4096];
        let len = profile.encode(&mut buffer).unwrap();
        let decoded = CardProfile::decode(&buffer[..len]).unwrap();
        assert_eq!(decoded, profile);
    }

    #[test]
    fn stored_profile_round_trips() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 4096];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        let decoded = decode_stored(&buffer[..len]).unwrap();
        assert_eq!(decoded, profile);
    }

    #[test]
    fn multi_system_round_trips() {
        let mut profile = CardProfile::target();
        let mut system = SystemProfile {
            code: 0xFE00,
            areas: Vec::new(),
            services: Vec::new(),
            system_key: [0; 8],
            idi: [0; 8],
            pmi: [0; 8],
        };
        let _ = system.areas.push(AreaProfile {
            code: 0x0000,
            end_service_code: 0xFFFE,
            key: [0; 8],
        });
        let mut service = ServiceProfile {
            code: 0x1A8B,
            attribute: 0x0B,
            key_version: 0x0000,
            blocks: Vec::new(),
            key: [0; 8],
        };
        let _ = service.blocks.push([0xAA; BLOCK_SIZE]);
        let _ = system.services.push(service);
        let _ = profile.systems.push(system);

        let mut buffer = [0u8; 4096];
        let len = profile.encode(&mut buffer).unwrap();
        let decoded = CardProfile::decode(&buffer[..len]).unwrap();
        assert_eq!(decoded, profile);
    }

    #[test]
    fn stored_profile_rejects_bad_magic() {
        let profile = CardProfile::target();
        let mut buffer = [0u8; 4096];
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
        let mut buffer = [0u8; 4096];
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
        let mut buffer = [0u8; 4096];
        let len = encode_stored(&profile, &mut buffer).unwrap();
        assert!(matches!(
            decode_stored(&buffer[..len - 1]),
            Err(StoreError::TooShort)
        ));
    }
}
