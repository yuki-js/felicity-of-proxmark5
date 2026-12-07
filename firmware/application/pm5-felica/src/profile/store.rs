//! Stored profile envelope: magic, version, length, CRC.

use crate::crc::crc16_xmodem;

use super::CardProfile;

/// Current profile format version.
pub const PROFILE_VERSION: u8 = 3;
/// Magic for the stored profile envelope.
pub const PROFILE_MAGIC: [u8; 2] = *b"PF";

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
