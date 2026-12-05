//! DES secure Write command (0x16).

use super::authentication::SecureState;
use crate::command::{CMD_WRITE, RES_WRITE};
use crate::frame::{MAX_FRAME, request_payload, target_frame_no_idm};
use crate::profile::{CardProfile, SystemProfile};
use crate::secure::des::{
    DES_BLOCK_SIZE, DES_MAC_SIZE, calculate_command_mac_des, check_packet_mac_des,
    decrypt_des_cbc_zero_iv_into, encrypt_des_cbc_zero_iv_into,
};
use crate::target::read_without_encryption::{
    MAX_READ_BLOCKS, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK, STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
    STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
    STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
};

/// Handles a secure Write command (0x16).
pub fn write_response_for(
    request: &[u8],
    profile: &mut CardProfile,
    system_code: u16,
    secure: &mut SecureState,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_WRITE)?;
    if payload.len() < 9 + DES_BLOCK_SIZE * 2 || payload[1..9] != profile.idm {
        return None;
    }
    let encrypted = &payload[9..];
    if !encrypted.len().is_multiple_of(DES_BLOCK_SIZE) || encrypted.len() > 240 {
        return None;
    }

    let mut plain = [0u8; 240];
    decrypt_des_cbc_zero_iv_into(encrypted, &secure.session_key, &mut plain[..encrypted.len()])
        .ok()?;
    let plain = &mut plain[..encrypted.len()];
    if !check_packet_mac_des(plain, CMD_WRITE) {
        return None;
    }

    if plain.len() < 8 + DES_MAC_SIZE {
        return None;
    }
    let body_len = plain.len() - DES_MAC_SIZE;
    if body_len < 8 {
        return None;
    }
    let tn = u16::from_le_bytes([plain[0], plain[1]]);
    if plain[2..8] != secure.transaction_id {
        return None;
    }
    if tn <= secure.transaction_number {
        return None;
    }

    let cmd_payload = &plain[8..body_len];
    let (sf1, sf2) = process_write(cmd_payload, profile, system_code, secure);

    let mut resp_plain = [0u8; 64];
    resp_plain[0..2].copy_from_slice(&tn.to_le_bytes());
    resp_plain[2..8].copy_from_slice(&secure.transaction_id);
    resp_plain[8] = sf1;
    resp_plain[9] = sf2;
    let mut resp_len = 10;
    let rem = resp_len % DES_BLOCK_SIZE;
    if rem != 0 {
        let pad = DES_BLOCK_SIZE - rem;
        for b in &mut resp_plain[resp_len..resp_len + pad] {
            *b = 0;
        }
        resp_len += pad;
    }

    let mac = calculate_command_mac_des(RES_WRITE, &resp_plain[..resp_len]).ok()?;
    resp_plain[resp_len..resp_len + DES_MAC_SIZE].copy_from_slice(&mac);
    resp_len += DES_MAC_SIZE;

    let mut encrypted_resp = [0u8; 64];
    encrypt_des_cbc_zero_iv_into(
        &resp_plain[..resp_len],
        &secure.session_key,
        &mut encrypted_resp[..resp_len],
    )
    .ok()?;

    secure.transaction_number = tn;
    target_frame_no_idm(RES_WRITE, &encrypted_resp[..resp_len])
}

fn process_write(
    cmd_payload: &[u8],
    profile: &mut CardProfile,
    system_code: u16,
    secure: &SecureState,
) -> (u8, u8) {
    if cmd_payload.is_empty() {
        return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
    }
    let block_count = cmd_payload[0] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
    }

    let mut blocks = [(0usize, 0u16); MAX_READ_BLOCKS];
    let mut cursor = 1usize;
    for index in 0..block_count {
        let Some(&d0) = cmd_payload.get(cursor) else {
            return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
        };
        let access_mode = (d0 >> 4) & 0x07;
        let service_order = (d0 & 0x0f) as usize;
        if access_mode != 0 {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
        }
        if service_order >= secure.service_count {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER);
        }
        let (block_number, element_len) = if d0 & 0x80 != 0 {
            let Some(&d1) = cmd_payload.get(cursor + 1) else {
                return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
            };
            (u16::from(d1), 2)
        } else {
            let Some(&d1) = cmd_payload.get(cursor + 1) else {
                return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
            };
            let Some(&d2) = cmd_payload.get(cursor + 2) else {
                return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
            };
            (u16::from_le_bytes([d1, d2]), 3)
        };
        blocks[index] = (service_order, block_number);
        cursor += element_len;
    }

    let data_end = cursor + 16 * block_count;
    if data_end > cmd_payload.len() {
        return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
    }

    let Some(system) = profile.system_mut(system_code) else {
        return (STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
    };
    for index in 0..block_count {
        let (service_order, block_number) = blocks[index];
        let service_code = secure.service_codes[service_order];
        let Some(service) = system.service_mut(service_code) else {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
        };
        let Some(block) = service.blocks.get_mut(block_number as usize) else {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER);
        };
        let off = cursor + 16 * index;
        block.copy_from_slice(&cmd_payload[off..off + 16]);
    }

    (STATUS_FLAG1_OK, STATUS_FLAG2_OK)
}
