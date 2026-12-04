//! Load and store the card profile in the platform flash region.

use pm5_felica::{CardProfile, StoreError, decode_stored};
use pm5_platform_api::ProfileFlash;

const HEADER_SIZE: usize = 5;
const CRC_SIZE: usize = 2;

/// Loads the stored profile from flash.
/// Returns `None` when the slot is empty, corrupt, or unsupported.
pub(crate) fn load<P: ProfileFlash>(flash: &P, buf: &mut [u8]) -> Option<CardProfile> {
    if buf.len() < HEADER_SIZE + CRC_SIZE {
        return None;
    }
    if !flash.profile_flash_read(0, &mut buf[..HEADER_SIZE]) {
        return None;
    }
    if buf[0] != pm5_felica::PROFILE_MAGIC[0] || buf[1] != pm5_felica::PROFILE_MAGIC[1] {
        return None;
    }
    let len = u16::from_le_bytes([buf[3], buf[4]]) as usize;
    let total = HEADER_SIZE.checked_add(len)?.checked_add(CRC_SIZE)?;
    if total > buf.len() || total > flash.profile_flash_size() {
        return None;
    }
    if !flash.profile_flash_read(0, &mut buf[..total]) {
        return None;
    }
    match decode_stored(&buf[..total]) {
        Ok(profile) => Some(profile),
        Err(
            StoreError::BadMagic
            | StoreError::BadVersion(_)
            | StoreError::BadCrc { .. }
            | StoreError::TooShort
            | StoreError::Postcard(_),
        ) => None,
    }
}
