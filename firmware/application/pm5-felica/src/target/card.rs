//! Profile-aware target responses.
//!
//! These functions answer from a [`CardProfile`] instead of the fixed test
//! constants, so the emulator can serve the default card data.

use crate::command::{
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE,
    RES_READ_WITHOUT_ENCRYPTION, RES_REQUEST_RESPONSE, RES_REQUEST_SERVICE,
};
use crate::frame::{MAX_FRAME, request_payload, target_frame};
use crate::profile::{BLOCK_SIZE, CardProfile, SystemProfile};
use crate::target::read_without_encryption::{
    MAX_READ_BLOCKS, MAX_READ_SERVICES, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK,
    STATUS_FLAG2_ILLEGAL_ACCESS_MODE, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE,
    STATUS_FLAG2_ILLEGAL_SERVICE_CODE, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
};

/// Builds the response to a Request Service command from the profile.
pub fn request_service_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SERVICE)?;
    if payload.len() < 10 || payload[1..9] != profile.idm {
        return None;
    }

    let node_count = payload[9] as usize;
    if node_count == 0 || node_count > 32 || payload.len() != 10 + 2 * node_count {
        return None;
    }

    let mut data = [0u8; 1 + 2 * 32];
    data[0] = node_count as u8;
    for (index, node) in payload[10..].as_chunks::<2>().0.iter().enumerate() {
        let node_code = u16::from_le_bytes(*node);
        let key_version = if let Some(service) = system.service(node_code) {
            service.key_version
        } else if node_code == 0xFFFF
            || node_code == system.code
            || system.areas.iter().any(|area| area.code == node_code)
        {
            0x0001
        } else {
            0xFFFF
        };
        data[1 + 2 * index..3 + 2 * index].copy_from_slice(&key_version.to_le_bytes());
    }

    target_frame(
        &profile.idm,
        RES_REQUEST_SERVICE,
        &data[..1 + 2 * node_count],
    )
}

/// Builds the response to a Request Response command from the profile.
pub fn request_response_response_for(
    request: &[u8],
    profile: &CardProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_RESPONSE)?;
    if payload.len() != 9 || payload[1..9] != profile.idm {
        return None;
    }

    target_frame(&profile.idm, RES_REQUEST_RESPONSE, &[0x00])
}

/// Builds the response to a Read Without Encryption command from the profile.
pub fn read_without_encryption_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_READ_WITHOUT_ENCRYPTION)?;
    if payload.len() < 11 || payload[1..9] != profile.idm {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return read_error(
            &profile.idm,
            STATUS_FLAG1_GENERAL,
            STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE,
        );
    }
    let service_end = 10 + 2 * service_count;
    if payload.len() < service_end + 1 {
        return None;
    }

    let mut services = [0u16; MAX_READ_SERVICES];
    for (index, service) in payload[10..service_end]
        .as_chunks::<2>()
        .0
        .iter()
        .enumerate()
    {
        services[index] = u16::from_le_bytes(*service);
    }
    for (index, &service) in services[..service_count].iter().enumerate() {
        let Some(svc) = system.service(service) else {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
            );
        };
        // Keyed services require Authentication1/2 and the secure Read command.
        if svc.requires_key() {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
            );
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return read_error(
            &profile.idm,
            STATUS_FLAG1_GENERAL,
            STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK,
        );
    }

    let mut blocks = [(0usize, 0u16); MAX_READ_BLOCKS];
    let mut cursor = service_end + 1;
    for (index, block) in blocks.iter_mut().take(block_count).enumerate() {
        let &d0 = payload.get(cursor)?;
        let access_mode = (d0 >> 4) & 0x07;
        let service_order = (d0 & 0x0f) as usize;
        if access_mode != 0 {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
            );
        }
        if service_order >= service_count {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_ORDER,
            );
        }
        let (block_number, element_len) = if d0 & 0x80 != 0 {
            let &d1 = payload.get(cursor + 1)?;
            (u16::from(d1), 2)
        } else {
            let &d1 = payload.get(cursor + 1)?;
            let &d2 = payload.get(cursor + 2)?;
            (u16::from_le_bytes([d1, d2]), 3)
        };
        *block = (service_order, block_number);
        cursor += element_len;
    }
    if cursor != payload.len() {
        return None;
    }

    let mut data = [0u8; 3 + BLOCK_SIZE * MAX_READ_BLOCKS];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = block_count as u8;
    for (index, &(service_order, block_number)) in blocks[..block_count].iter().enumerate() {
        let Some(service) = system.service(services[service_order]) else {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
            );
        };
        let Some(block) = service.blocks.get(block_number as usize) else {
            return read_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
            );
        };
        let offset = 3 + BLOCK_SIZE * index;
        data[offset..offset + BLOCK_SIZE].copy_from_slice(block);
    }

    target_frame(
        &profile.idm,
        RES_READ_WITHOUT_ENCRYPTION,
        &data[..3 + BLOCK_SIZE * block_count],
    )
}

fn read_error(
    idm: &[u8; 8],
    status_flag1: u8,
    status_flag2: u8,
) -> Option<([u8; MAX_FRAME], usize)> {
    target_frame(
        idm,
        RES_READ_WITHOUT_ENCRYPTION,
        &[status_flag1, status_flag2],
    )
}
