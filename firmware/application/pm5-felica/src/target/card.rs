//! Profile-aware target responses.
//!
//! These functions answer from a [`CardProfile`] instead of the fixed test
//! constants, so the emulator can serve the default card data.

use crate::command::{
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE,
    CMD_REQUEST_SYSTEM_CODE, CMD_SEARCH_SERVICE_CODE, CMD_WRITE_WITHOUT_ENCRYPTION,
    RES_READ_WITHOUT_ENCRYPTION, RES_REQUEST_RESPONSE, RES_REQUEST_SERVICE,
    RES_REQUEST_SYSTEM_CODE, RES_SEARCH_SERVICE_CODE, RES_WRITE_WITHOUT_ENCRYPTION,
};
use crate::frame::{MAX_FRAME, request_payload, target_frame};
use crate::profile::{BLOCK_SIZE, CardProfile, MAX_SYSTEMS, SystemProfile};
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
        let key_version = system.node_key_version(node_code).unwrap_or(0xFFFF);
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

/// Builds the response to a Request System Code command from the profile.
pub fn request_system_code_response_for(
    request: &[u8],
    profile: &CardProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SYSTEM_CODE)?;
    if payload.len() != 9 || payload[1..9] != profile.idm {
        return None;
    }

    let count = profile.systems.len();
    if count == 0 || count > 0xFF {
        return None;
    }
    let mut data = [0u8; 1 + 2 * MAX_SYSTEMS];
    data[0] = count as u8;
    for (index, system) in profile.systems.iter().enumerate() {
        let bytes = system.code.to_be_bytes();
        data[1 + index * 2] = bytes[0];
        data[2 + index * 2] = bytes[1];
    }
    target_frame(&profile.idm, RES_REQUEST_SYSTEM_CODE, &data[..1 + count * 2])
}

/// Builds the response to a Search Service Code command from the profile.
pub fn search_service_code_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_SEARCH_SERVICE_CODE)?;
    if payload.len() != 11 || payload[1..9] != profile.idm {
        return None;
    }

    let index = u16::from_le_bytes([payload[9], payload[10]]) as usize;
    for (pos, node) in system.searchable_nodes().enumerate() {
        if pos != index {
            continue;
        }
        match node {
            crate::profile::NodeProfile::Area {
                code,
                end_service_code,
                ..
            } => {
                let mut data = [0u8; 4];
                data[0..2].copy_from_slice(&code.to_le_bytes());
                data[2..4].copy_from_slice(&end_service_code.to_le_bytes());
                return target_frame(&profile.idm, RES_SEARCH_SERVICE_CODE, &data);
            }
            crate::profile::NodeProfile::Service { code, .. } => {
                let data = code.to_le_bytes();
                return target_frame(&profile.idm, RES_SEARCH_SERVICE_CODE, &data);
            }
            crate::profile::NodeProfile::System { .. } => {}
        }
    }

    target_frame(&profile.idm, RES_SEARCH_SERVICE_CODE, &[0xFF, 0xFF])
}

/// Builds the response to a Write Without Encryption command and updates the profile.
pub fn write_without_encryption_response_for(
    request: &[u8],
    profile: &mut CardProfile,
    system_code: u16,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_WRITE_WITHOUT_ENCRYPTION)?;
    if payload.len() < 11 || payload[1..9] != profile.idm {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return write_error(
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
    // Validate services exist in system.
    {
        let system = profile.system(system_code)?;
        for (index, &service) in services[..service_count].iter().enumerate() {
            if system.service(service).is_none() {
                return write_error(
                    &profile.idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
                );
            }
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return write_error(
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
            return write_error(
                &profile.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
            );
        }
        if service_order >= service_count {
            return write_error(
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

    let data_end = cursor + BLOCK_SIZE * block_count;
    if data_end != payload.len() {
        return None;
    }

    // Validate block numbers exist before mutating.
    {
        let system = profile.system(system_code)?;
        for (index, &(service_order, block_number)) in blocks[..block_count].iter().enumerate() {
            let Some(service) = system.service(services[service_order]) else {
                return write_error(
                    &profile.idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
                );
            };
            if service.blocks.get(block_number as usize).is_none() {
                return write_error(
                    &profile.idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
                );
            }
        }
    }

    // Apply writes.
    let system = profile
        .systems
        .iter_mut()
        .find(|s| s.code == system_code)?;
    for (i, &(service_order, block_number)) in blocks[..block_count].iter().enumerate() {
        let service_code = services[service_order];
        let blocks_vec = system.nodes.iter_mut().find_map(|node| match node {
            crate::profile::NodeProfile::Service { code, blocks, .. } if *code == service_code => {
                Some(blocks)
            }
            _ => None,
        })?;
        let offset = cursor + BLOCK_SIZE * i;
        let dst = blocks_vec.get_mut(block_number as usize)?;
        dst.copy_from_slice(&payload[offset..offset + BLOCK_SIZE]);
    }

    target_frame(
        &profile.idm,
        RES_WRITE_WITHOUT_ENCRYPTION,
        &[STATUS_FLAG1_OK, STATUS_FLAG2_OK],
    )
}

fn write_error(idm: &[u8; 8], status_flag1: u8, status_flag2: u8) -> Option<([u8; MAX_FRAME], usize)> {
    target_frame(idm, RES_WRITE_WITHOUT_ENCRYPTION, &[status_flag1, status_flag2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{TARGET_PREAMBLE, TARGET_TRAILER, request_payload};
    use crate::test_support::{target_data, target_request};

    fn resp_body(resp: &[u8], len: usize, command: u8) -> &[u8] {
        request_payload(&resp[TARGET_PREAMBLE..len - TARGET_TRAILER], command).unwrap()
    }

    #[test]
    fn request_system_code_returns_profile_systems() {
        let profile = CardProfile::target();
        let request = target_request(CMD_REQUEST_SYSTEM_CODE, &target_data(&[]));
        let (resp, len) = request_system_code_response_for(&request, &profile).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_SYSTEM_CODE);
        assert_eq!(&body[1..9], &profile.idm);
        assert_eq!(body[9], 1);
        assert_eq!(&body[10..12], &0x0123u16.to_be_bytes());
    }

    #[test]
    fn search_service_code_returns_area_service_then_ffff() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();

        for (index, expected) in [
            (0u16, [0x00u8, 0x00, 0xFE, 0xFF].as_slice()),
            (1u16, [0x0B, 0x00].as_slice()),
            (2u16, [0x09, 0x00].as_slice()),
            (3u16, [0xFF, 0xFF].as_slice()),
        ] {
            let mut extra = [0u8; 2];
            extra.copy_from_slice(&index.to_le_bytes());
            let request = target_request(CMD_SEARCH_SERVICE_CODE, &target_data(&extra));
            let (resp, len) =
                search_service_code_response_for(&request, &profile, system).unwrap();
            let body = resp_body(&resp, len, RES_SEARCH_SERVICE_CODE);
            assert_eq!(&body[9..9 + expected.len()], expected);
        }
    }

    #[test]
    fn write_without_encryption_updates_block() {
        let mut profile = CardProfile::target();
        let mut extra = [0u8; 1 + 2 + 1 + 2 + 16];
        extra[0] = 1; // service count
        extra[1..3].copy_from_slice(&0x0009u16.to_le_bytes());
        extra[3] = 1; // block count
        extra[4] = 0x80; // 2-byte block element, access mode 0, service order 0
        extra[5] = 0x00; // block number 0
        for i in 0..16 {
            extra[6 + i] = i as u8;
        }
        let request = target_request(CMD_WRITE_WITHOUT_ENCRYPTION, &target_data(&extra));
        let (resp, len) =
            write_without_encryption_response_for(&request, &mut profile, 0x0123).unwrap();
        let body = resp_body(&resp, len, RES_WRITE_WITHOUT_ENCRYPTION);
        assert_eq!(body[9], STATUS_FLAG1_OK);
        assert_eq!(body[10], STATUS_FLAG2_OK);
        let block = profile.system(0x0123).unwrap().service(0x0009).unwrap().blocks[0];
        assert_eq!(block, core::array::from_fn::<u8, 16, _>(|i| i as u8));
    }
}
