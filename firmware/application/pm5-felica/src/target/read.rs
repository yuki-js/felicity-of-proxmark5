//! DES secure Read command (0x14).

use super::authentication::SecureState;
use crate::command::{CMD_READ, RES_READ};
use crate::frame::{MAX_FRAME, request_payload, target_frame_no_idm};
use crate::profile::SystemProfile;
use crate::secure::des::{
    DES_BLOCK_SIZE, DES_MAC_SIZE, calculate_command_mac_des, check_packet_mac_des,
    decrypt_des_cbc_zero_iv_into, encrypt_des_cbc_zero_iv_into,
};
use crate::target::read_without_encryption::{
    MAX_READ_BLOCKS, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK, STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
    STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
    STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
};

/// Handles a secure Read command (0x14).
pub fn read_response_for(
    request: &[u8],
    system: &SystemProfile,
    secure: &mut SecureState,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_READ)?;
    // Secure commands carry no IDm: the session established by
    // Authentication1/2 identifies the card and system.
    if payload.len() < 1 + DES_BLOCK_SIZE * 2 {
        return None;
    }
    let encrypted = &payload[1..];
    if !encrypted.len().is_multiple_of(DES_BLOCK_SIZE) || encrypted.len() > 240 {
        return None;
    }

    let mut plain = [0u8; 240];
    decrypt_des_cbc_zero_iv_into(
        encrypted,
        &secure.session_key,
        &mut plain[..encrypted.len()],
    )
    .ok()?;
    let plain = &mut plain[..encrypted.len()];
    if !check_packet_mac_des(plain, CMD_READ) {
        return None;
    }

    // P' = TN(2) || TID(6) || CommandPayload || padding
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
    let response_tn = tn.checked_add(1)?;

    let cmd_payload = &plain[8..body_len];
    let (sf1, sf2, block_data, block_data_len) = process_read(cmd_payload, system, secure);

    // Build response: TN,TID,SF1,SF2,[n,data...]
    let mut resp_plain = [0u8; 256];
    resp_plain[0..2].copy_from_slice(&response_tn.to_le_bytes());
    resp_plain[2..8].copy_from_slice(&secure.transaction_id);
    resp_plain[8] = sf1;
    resp_plain[9] = sf2;
    let mut resp_len = 10;
    if sf1 == STATUS_FLAG1_OK {
        resp_plain[10..10 + block_data_len].copy_from_slice(&block_data[..block_data_len]);
        resp_len += block_data_len;
    }

    // pad to 8
    let rem = resp_len % DES_BLOCK_SIZE;
    if rem != 0 {
        let pad = DES_BLOCK_SIZE - rem;
        for b in &mut resp_plain[resp_len..resp_len + pad] {
            *b = 0;
        }
        resp_len += pad;
    }

    let mac = calculate_command_mac_des(RES_READ, &resp_plain[..resp_len]).ok()?;
    resp_plain[resp_len..resp_len + DES_MAC_SIZE].copy_from_slice(&mac);
    resp_len += DES_MAC_SIZE;

    let mut encrypted_resp = [0u8; 256];
    encrypt_des_cbc_zero_iv_into(
        &resp_plain[..resp_len],
        &secure.session_key,
        &mut encrypted_resp[..resp_len],
    )
    .ok()?;

    secure.transaction_number = response_tn;
    target_frame_no_idm(RES_READ, &encrypted_resp[..resp_len])
}

fn process_read(
    cmd_payload: &[u8],
    system: &SystemProfile,
    secure: &SecureState,
) -> (u8, u8, [u8; 1 + 16 * MAX_READ_BLOCKS], usize) {
    let mut out = [0u8; 1 + 16 * MAX_READ_BLOCKS];
    if cmd_payload.is_empty() {
        return (
            STATUS_FLAG1_GENERAL,
            STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
            out,
            0,
        );
    }
    let block_count = cmd_payload[0] as usize;
    // The encrypted response length byte limits a successful secure Read
    // response to fourteen Blocks.
    if block_count == 0 || block_count > MAX_READ_BLOCKS.min(14) {
        return (
            STATUS_FLAG1_GENERAL,
            STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
            out,
            0,
        );
    }

    let mut blocks = [(0usize, 0u16); MAX_READ_BLOCKS];
    let mut cursor = 1usize;
    for (index, block_slot) in blocks.iter_mut().enumerate().take(block_count) {
        let Some(&d0) = cmd_payload.get(cursor) else {
            return (
                STATUS_FLAG1_GENERAL,
                STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
                out,
                0,
            );
        };
        let access_mode = (d0 >> 4) & 0x07;
        let service_order = (d0 & 0x0f) as usize;
        if access_mode != 0 {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE, out, 0);
        }
        if service_order >= secure.service_count {
            return (
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_ORDER,
                out,
                0,
            );
        }
        let (block_number, element_len) = if d0 & 0x80 != 0 {
            let Some(&d1) = cmd_payload.get(cursor + 1) else {
                return (
                    STATUS_FLAG1_GENERAL,
                    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
                    out,
                    0,
                );
            };
            (u16::from(d1), 2)
        } else {
            let Some(&d1) = cmd_payload.get(cursor + 1) else {
                return (
                    STATUS_FLAG1_GENERAL,
                    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
                    out,
                    0,
                );
            };
            let Some(&d2) = cmd_payload.get(cursor + 2) else {
                return (
                    STATUS_FLAG1_GENERAL,
                    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
                    out,
                    0,
                );
            };
            (u16::from_le_bytes([d1, d2]), 3)
        };
        *block_slot = (service_order, block_number);
        cursor += element_len;
    }
    // allow trailing padding bytes

    out[0] = block_count as u8;
    for (index, &(service_order, block_number)) in blocks.iter().enumerate().take(block_count) {
        let service_code = secure.service_codes[service_order];
        let Some(service) = system.service(service_code) else {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE, out, 0);
        };
        let Some(block) = system.service_blocks(service).get(block_number as usize) else {
            return ((index + 1) as u8, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER, out, 0);
        };
        let offset = 1 + 16 * index;
        out[offset..offset + 16].copy_from_slice(block);
    }
    (STATUS_FLAG1_OK, STATUS_FLAG2_OK, out, 1 + 16 * block_count)
}
