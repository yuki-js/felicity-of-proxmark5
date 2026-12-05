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
        if system.service(service).is_none() {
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

fn read_error(idm: &[u8; 8], status_flag1: u8, status_flag2: u8) -> Option<([u8; MAX_FRAME], usize)> {
    target_frame(idm, RES_READ_WITHOUT_ENCRYPTION, &[status_flag1, status_flag2])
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
    let mut pos = 0usize;
    // Directory order: areas in order, then services in order.
    for area in system.areas.iter() {
        if pos == index {
            let mut data = [0u8; 4];
            data[0..2].copy_from_slice(&area.code.to_le_bytes());
            data[2..4].copy_from_slice(&area.end_service_code.to_le_bytes());
            return target_frame(&profile.idm, RES_SEARCH_SERVICE_CODE, &data);
        }
        pos += 1;
    }
    for service in system.services.iter() {
        if pos == index {
            let data = service.code.to_le_bytes();
            return target_frame(&profile.idm, RES_SEARCH_SERVICE_CODE, &data);
        }
        pos += 1;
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
        let service = system
            .services
            .iter_mut()
            .find(|s| s.code == service_code)?;
        let offset = cursor + BLOCK_SIZE * i;
        let dst = service.blocks.get_mut(block_number as usize)?;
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

/// Builds the response to a Request Service v2 command.
pub fn request_service_v2_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    use crate::command::{CMD_REQUEST_SERVICE_V2, RES_REQUEST_SERVICE_V2};
    let payload = request_payload(request, CMD_REQUEST_SERVICE_V2)?;
    if payload.len() < 10 || payload[1..9] != profile.idm { return None; }
    let node_count = payload[9] as usize;
    if node_count == 0 || node_count > 32 || payload.len() != 10 + 2 * node_count { return None; }
    // status1,status2,crypto_id,node_count + 2n key versions (DES-only)
    let mut data = [0u8; 4 + 2 * 32];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = 0x00; // crypto_id: DES/key-version list
    data[3] = node_count as u8;
    for (index, node) in payload[10..].as_chunks::<2>().0.iter().enumerate() {
        let node_code = u16::from_le_bytes(*node);
        let key_version = if let Some(service) = system.service(node_code) {
            service.key_version
        } else if node_code == 0xFFFF || node_code == system.code || system.areas.iter().any(|a| a.code == node_code) {
            0x0001
        } else {
            0xFFFF
        };
        data[4 + 2 * index..6 + 2 * index].copy_from_slice(&key_version.to_le_bytes());
    }
    target_frame(&profile.idm, RES_REQUEST_SERVICE_V2, &data[..4 + 2 * node_count])
}

/// Builds the response to a Request Specification Version command.
pub fn request_specification_version_response_for(
    request: &[u8],
    profile: &CardProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    use crate::command::{CMD_REQUEST_SPECIFICATION_VERSION, RES_REQUEST_SPECIFICATION_VERSION};
    let payload = request_payload(request, CMD_REQUEST_SPECIFICATION_VERSION)?;
    if payload.len() != 11 || payload[1..9] != profile.idm { return None; }
    // reserved must be 0000
    if payload[9] != 0x00 || payload[10] != 0x00 { return None; }
    // status1,status2,format_version,basic_version(2 LE),option_count,option_versions...
    let data = [STATUS_FLAG1_OK, STATUS_FLAG2_OK, 0x00, 0x00, 0x00, 0x00];
    target_frame(&profile.idm, RES_REQUEST_SPECIFICATION_VERSION, &data)
}

/// Builds the response to a Reset Mode command.
pub fn reset_mode_response_for(
    request: &[u8],
    profile: &CardProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    use crate::command::{CMD_RESET_MODE, RES_RESET_MODE};
    let payload = request_payload(request, CMD_RESET_MODE)?;
    if payload.len() != 11 || payload[1..9] != profile.idm { return None; }
    if payload[9] != 0x00 || payload[10] != 0x00 { return None; }
    target_frame(&profile.idm, RES_RESET_MODE, &[STATUS_FLAG1_OK, STATUS_FLAG2_OK])
}

/// Builds the response to a Get System Status command.
pub fn get_system_status_response_for(
    request: &[u8],
    profile: &CardProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    use crate::command::{CMD_GET_SYSTEM_STATUS, RES_GET_SYSTEM_STATUS};
    let payload = request_payload(request, CMD_GET_SYSTEM_STATUS)?;
    if payload.len() != 11 || payload[1..9] != profile.idm { return None; }
    if payload[9] != 0x00 || payload[10] != 0x00 { return None; }
    // status1,status2,flag,data_len
    let data = [STATUS_FLAG1_OK, STATUS_FLAG2_OK, 0x00, 0x00];
    target_frame(&profile.idm, RES_GET_SYSTEM_STATUS, &data)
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

    #[test]
    fn request_service_v2_returns_key_versions() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let mut extra = [0u8; 1 + 2];
        extra[0] = 1;
        extra[1..3].copy_from_slice(&0x000Bu16.to_le_bytes());
        let request = target_request(crate::command::CMD_REQUEST_SERVICE_V2, &target_data(&extra));
        let (resp, len) = request_service_v2_response_for(&request, &profile, system).unwrap();
        let body = resp_body(&resp, len, crate::command::RES_REQUEST_SERVICE_V2);
        assert_eq!(body[9], STATUS_FLAG1_OK);
        assert_eq!(body[10], STATUS_FLAG2_OK);
        assert_eq!(body[12], 1); // node count
        assert_eq!(&body[13..15], &0x0000u16.to_le_bytes());
    }

    #[test]
    fn request_specification_version_reset_mode_and_system_status() {
        let profile = CardProfile::target();
        let req = target_request(crate::command::CMD_REQUEST_SPECIFICATION_VERSION, &target_data(&[0x00,0x00]));
        let (resp,len)=request_specification_version_response_for(&req,&profile).unwrap();
        let body=resp_body(&resp,len,crate::command::RES_REQUEST_SPECIFICATION_VERSION);
        assert_eq!(&body[9..12], &[STATUS_FLAG1_OK, STATUS_FLAG2_OK, 0x00]);

        let req = target_request(crate::command::CMD_RESET_MODE, &target_data(&[0x00,0x00]));
        let (resp,len)=reset_mode_response_for(&req,&profile).unwrap();
        let body=resp_body(&resp,len,crate::command::RES_RESET_MODE);
        assert_eq!(&body[9..11], &[STATUS_FLAG1_OK, STATUS_FLAG2_OK]);

        let req = target_request(crate::command::CMD_GET_SYSTEM_STATUS, &target_data(&[0x00,0x00]));
        let (resp,len)=get_system_status_response_for(&req,&profile).unwrap();
        let body=resp_body(&resp,len,crate::command::RES_GET_SYSTEM_STATUS);
        assert_eq!(&body[9..11], &[STATUS_FLAG1_OK, STATUS_FLAG2_OK]);
    }

    #[test]
    fn compat_commands_reject_bad_requests() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();

        // Request Service v2: unknown node => FFFF, bad count/length => None
        let mut extra = [0u8; 1 + 2];
        extra[0] = 1;
        extra[1..3].copy_from_slice(&0x1234u16.to_le_bytes());
        let req = target_request(crate::command::CMD_REQUEST_SERVICE_V2, &target_data(&extra));
        let (resp,len)=request_service_v2_response_for(&req,&profile,system).unwrap();
        let body=resp_body(&resp,len,crate::command::RES_REQUEST_SERVICE_V2);
        assert_eq!(&body[13..15], &0xFFFFu16.to_le_bytes());
        let bad = target_request(crate::command::CMD_REQUEST_SERVICE_V2, &target_data(&[0x01])); // truncated
        assert!(request_service_v2_response_for(&bad,&profile,system).is_none());

        // bad reserved / bad idm
        let bad = target_request(crate::command::CMD_REQUEST_SPECIFICATION_VERSION, &target_data(&[0x01,0x00]));
        assert!(request_specification_version_response_for(&bad,&profile).is_none());
        let bad = target_request(crate::command::CMD_RESET_MODE, &target_data(&[0x00,0x01]));
        assert!(reset_mode_response_for(&bad,&profile).is_none());
        let bad = target_request(crate::command::CMD_GET_SYSTEM_STATUS, &target_data(&[0x00,0x01]));
        assert!(get_system_status_response_for(&bad,&profile).is_none());
    }
}
