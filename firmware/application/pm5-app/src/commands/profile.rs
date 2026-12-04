use pm5_platform_api::Platform;
use pm5_protocol::Command;

use super::{Link, reply};

pub(super) fn get_profile<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    raw: &mut [u8; 16384],
    profile: &pm5_felica::CardProfile,
    profile_rx_total: &mut usize,
    profile_rx_filled: &mut usize,
    sequence: u8,
    offset: u16,
) {
    *profile_rx_total = 0;
    *profile_rx_filled = 0;
    let total = match pm5_felica::encode_stored(profile, raw) {
        Ok(len) => len,
        Err(_) => 0,
    };
    let offset = offset as usize;
    let mut payload = [0u8; 512];
    let total_u16 = total.min(u16::MAX as usize) as u16;
    payload[0..2].copy_from_slice(&total_u16.to_le_bytes());
    let off_u16 = offset.min(u16::MAX as usize) as u16;
    payload[2..4].copy_from_slice(&off_u16.to_le_bytes());
    let available = total.saturating_sub(offset);
    let chunk = available.min(payload.len() - 4);
    if chunk > 0 && offset + chunk <= raw.len() {
        payload[4..4 + chunk].copy_from_slice(&raw[offset..offset + chunk]);
    }
    reply(
        services,
        link,
        output,
        Command::GetProfile,
        sequence,
        &payload[..4 + chunk],
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn set_profile<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    raw: &mut [u8; 16384],
    profile: &mut pm5_felica::CardProfile,
    profile_rx_total: &mut usize,
    profile_rx_filled: &mut usize,
    sequence: u8,
    total: usize,
    offset: usize,
    payload: &[u8],
) {
    const STATUS_ACCEPTED: u8 = 0;
    const STATUS_STORED: u8 = 1;
    const STATUS_BAD_REQUEST: u8 = 2;
    const STATUS_INVALID_PROFILE: u8 = 3;
    const STATUS_FLASH_ERROR: u8 = 4;

    let status = (|| -> u8 {
        if payload.len() < 4 {
            return STATUS_BAD_REQUEST;
        }
        let data = &payload[4..];
        if total == 0 || total > raw.len() || total > services.profile_flash_size() {
            return STATUS_BAD_REQUEST;
        }
        if offset.checked_add(data.len()).is_none_or(|end| end > total) {
            return STATUS_BAD_REQUEST;
        }

        if offset == 0 || *profile_rx_total != total {
            *profile_rx_total = total;
            *profile_rx_filled = 0;
        }
        if offset != *profile_rx_filled {
            return STATUS_BAD_REQUEST;
        }

        raw[offset..offset + data.len()].copy_from_slice(data);
        *profile_rx_filled += data.len();

        if *profile_rx_filled < *profile_rx_total {
            return STATUS_ACCEPTED;
        }

        let total = *profile_rx_total;
        let decoded = match pm5_felica::decode_stored(&raw[..total]) {
            Ok(profile) => profile,
            Err(_) => {
                *profile_rx_total = 0;
                *profile_rx_filled = 0;
                return STATUS_INVALID_PROFILE;
            }
        };

        let ok = services.profile_flash_erase()
            && services.profile_flash_write(0, &raw[..total]);
        *profile_rx_total = 0;
        *profile_rx_filled = 0;
        if !ok {
            return STATUS_FLASH_ERROR;
        }
        *profile = decoded;
        STATUS_STORED
    })();

    reply(
        services,
        link,
        output,
        Command::SetProfile,
        sequence,
        &[status],
    );
}
