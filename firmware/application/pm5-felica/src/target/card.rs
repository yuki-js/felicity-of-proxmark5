//! Profile-aware target responses.
//!
//! These functions answer from a [`CardProfile`] instead of the fixed test
//! constants, so the emulator can serve the default card data.

use crate::command::{
    CMD_GET_SYSTEM_STATUS, CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_PRODUCT_INFORMATION,
    CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE, CMD_REQUEST_SPECIFICATION_VERSION,
    CMD_REQUEST_SYSTEM_CODE, CMD_RESET_MODE, CMD_SEARCH_SERVICE_CODE,
    CMD_WRITE_WITHOUT_ENCRYPTION, RES_GET_SYSTEM_STATUS, RES_READ_WITHOUT_ENCRYPTION,
    RES_REQUEST_PRODUCT_INFORMATION, RES_REQUEST_RESPONSE, RES_REQUEST_SERVICE,
    RES_REQUEST_SPECIFICATION_VERSION, RES_REQUEST_SYSTEM_CODE, RES_RESET_MODE,
    RES_SEARCH_SERVICE_CODE, RES_WRITE_WITHOUT_ENCRYPTION,
};
use crate::frame::{MAX_FRAME, request_payload, target_frame};
use crate::profile::{
    BLOCK_SIZE, CardProfile, MAX_PRODUCT_INFORMATION, MAX_SPECIFICATION_VERSION, MAX_SYSTEMS,
    MAX_SYSTEM_STATUS_DATA, NO_KEY_VERSION, NodeKind, SYSTEM_NODE_CODE, SystemProfile,
};
use crate::target::read_without_encryption::{
    MAX_READ_BLOCKS, MAX_READ_SERVICES, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK,
    STATUS_FLAG2_ILLEGAL_ACCESS_MODE, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE,
    STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE, STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
    STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
};

/// Builds the response to a Request Service command from the profile.
pub fn request_service_response_for(
    request: &[u8],
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SERVICE)?;
    if payload.len() < 10 || payload[1..9] != system.idm {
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
        let key_version = system
            .node(node_code)
            .map_or(NO_KEY_VERSION, |node| node.key_version);
        data[1 + 2 * index..3 + 2 * index].copy_from_slice(&key_version.to_le_bytes());
    }

    target_frame(&system.idm, RES_REQUEST_SERVICE, &data[..1 + 2 * node_count])
}

/// Builds the response to a Request Response command from the profile.
/// `mode` is the session mode reported to the reader (0, 1, or 2).
pub fn request_response_response_for(
    request: &[u8],
    system: &SystemProfile,
    mode: u8,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_RESPONSE)?;
    if payload.len() != 9 || payload[1..9] != system.idm {
        return None;
    }

    target_frame(&system.idm, RES_REQUEST_RESPONSE, &[mode])
}

/// Builds the response to a Reset Mode command from the profile.
pub fn reset_mode_response_for(
    request: &[u8],
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_RESET_MODE)?;
    // Command packet: command code, IDm, and two reserved bytes. The
    // reserved bytes are ignored, as on a card.
    if payload.len() != 11 || payload[1..9] != system.idm {
        return None;
    }

    target_frame(&system.idm, RES_RESET_MODE, &[0x00, 0x00])
}

/// Builds the response to a Get System Status command from the profile.
///
/// The two reserved request bytes are ignored, as a card accepts any value
/// there. A System without stored status information draws no response.
pub fn get_system_status_response_for(
    request: &[u8],
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_GET_SYSTEM_STATUS)?;
    if payload.len() != 11 || payload[1..9] != system.idm {
        return None;
    }

    let status = system.system_status.as_ref()?;
    let mut data = [0u8; 4 + MAX_SYSTEM_STATUS_DATA];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = status.flag;
    data[3] = status.data.len() as u8;
    data[4..4 + status.data.len()].copy_from_slice(&status.data);
    target_frame(
        &system.idm,
        RES_GET_SYSTEM_STATUS,
        &data[..4 + status.data.len()],
    )
}

/// Builds the response to a Request Product Information command from the
/// profile. A card profile without product information draws no response.
pub fn request_product_information_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_PRODUCT_INFORMATION)?;
    if payload.len() != 9 || payload[1..9] != system.idm {
        return None;
    }

    let information = profile.product_information.as_ref()?;
    let mut data = [0u8; 3 + MAX_PRODUCT_INFORMATION];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = information.len() as u8;
    data[3..3 + information.len()].copy_from_slice(information);
    target_frame(
        &system.idm,
        RES_REQUEST_PRODUCT_INFORMATION,
        &data[..3 + information.len()],
    )
}

/// Builds the response to a Request Specification Version command from the
/// profile. Stored data that does not parse as a format-0 version with BCD
/// option versions draws no response.
pub fn request_specification_version_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SPECIFICATION_VERSION)?;
    if payload.len() != 11 || payload[1..9] != system.idm {
        return None;
    }

    let version = profile.specification_version.as_ref()?;
    if !specification_version_valid(version) {
        return None;
    }
    let mut data = [0u8; 2 + MAX_SPECIFICATION_VERSION];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2..2 + version.len()].copy_from_slice(version);
    target_frame(
        &system.idm,
        RES_REQUEST_SPECIFICATION_VERSION,
        &data[..2 + version.len()],
    )
}

/// Validates stored specification-version data: format version 0x00, the
/// basic version, an option count matching the remaining length, and BCD
/// digits with the 0x80 marker in every version value.
fn specification_version_valid(version: &[u8]) -> bool {
    if version.len() < 4 || version[0] != 0x00 {
        return false;
    }
    let option_count = version[3] as usize;
    if version.len() != 4 + 2 * option_count {
        return false;
    }
    let valid_version = |value: &[u8]| {
        value[1] & 0xF0 == 0x80 && (value[1] & 0x0F) <= 9 && (value[0] >> 4) <= 9 && (value[0] & 0x0F) <= 9
    };
    valid_version(&version[1..3])
        && version[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .all(|option| valid_version(option))
}

/// Builds the response to a Read Without Encryption command from the profile.
pub fn read_without_encryption_response_for(
    request: &[u8],
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_READ_WITHOUT_ENCRYPTION)?;
    if payload.len() < 11 || payload[1..9] != system.idm {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return read_error(
            &system.idm,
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
        if service == SYSTEM_NODE_CODE {
            return read_error(
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
            );
        }
        let Some(svc) = system.service(service) else {
            return read_error(
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE,
            );
        };
        // Keyed services require Authentication1/2 and the secure Read command.
        if svc.requires_key() {
            return read_error(
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE,
            );
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return read_error(
            &system.idm,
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
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
            );
        }
        if service_order >= service_count {
            return read_error(
                &system.idm,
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
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
            );
        };
        let Some(block) = system.service_blocks(service).get(block_number as usize) else {
            return read_error(
                &system.idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
            );
        };
        let offset = 3 + BLOCK_SIZE * index;
        data[offset..offset + BLOCK_SIZE].copy_from_slice(block);
    }

    target_frame(
        &system.idm,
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
    active_system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SYSTEM_CODE)?;
    if payload.len() != 9 || payload[1..9] != active_system.idm {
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
    target_frame(&active_system.idm, RES_REQUEST_SYSTEM_CODE, &data[..1 + count * 2])
}

/// Builds the response to a Search Service Code command from the profile.
pub fn search_service_code_response_for(
    request: &[u8],
    system: &SystemProfile,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_SEARCH_SERVICE_CODE)?;
    if payload.len() != 11 || payload[1..9] != system.idm {
        return None;
    }

    let index = u16::from_le_bytes([payload[9], payload[10]]) as usize;
    let mut pos = 0usize;
    // Directory order: nodes in code order. The FFFFh System node is the
    // end marker and is not listed.
    for node in system.nodes.iter() {
        if node.code == SYSTEM_NODE_CODE {
            continue;
        }
        if pos != index {
            pos += 1;
            continue;
        }
        match node.kind {
            NodeKind::Area { end_service_code } => {
                let mut data = [0u8; 4];
                data[0..2].copy_from_slice(&node.code.to_le_bytes());
                data[2..4].copy_from_slice(&end_service_code.to_le_bytes());
                return target_frame(&system.idm, RES_SEARCH_SERVICE_CODE, &data);
            }
            NodeKind::Service { .. } => {
                let data = node.code.to_le_bytes();
                return target_frame(&system.idm, RES_SEARCH_SERVICE_CODE, &data);
            }
            NodeKind::System => unreachable!(),
        }
    }

    target_frame(&system.idm, RES_SEARCH_SERVICE_CODE, &[0xFF, 0xFF])
}

/// Builds the response to a Write Without Encryption command and updates the profile.
pub fn write_without_encryption_response_for(
    request: &[u8],
    profile: &mut CardProfile,
    system_code: u16,
) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_WRITE_WITHOUT_ENCRYPTION)?;
    let idm = profile.system(system_code)?.idm;
    if payload.len() < 11 || payload[1..9] != idm {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return write_error(
            &idm,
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
    // Validate services exist in system and permit a key-free write.
    {
        let system = profile.system(system_code)?;
        for (index, &service) in services[..service_count].iter().enumerate() {
            if service == SYSTEM_NODE_CODE {
                return write_error(
                    &idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
                );
            }
            let Some(svc) = system.service(service) else {
                return write_error(
                    &idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE,
                );
            };
            if svc.requires_key() || !svc.allows_write() {
                return write_error(
                    &idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE,
                );
            }
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return write_error(
            &idm,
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
                &idm,
                (index + 1) as u8,
                STATUS_FLAG2_ILLEGAL_ACCESS_MODE,
            );
        }
        if service_order >= service_count {
            return write_error(
                &idm,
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
                    &idm,
                    (index + 1) as u8,
                    STATUS_FLAG2_ILLEGAL_SERVICE_CODE,
                );
            };
            if system.service_blocks(service).get(block_number as usize).is_none() {
                return write_error(
                    &idm,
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
        let NodeKind::Service { block_start, .. } = system.service(service_code)?.kind else {
            return None;
        };
        let offset = cursor + BLOCK_SIZE * i;
        let dst = &mut system.blocks[block_start as usize + block_number as usize];
        dst.copy_from_slice(&payload[offset..offset + BLOCK_SIZE]);
    }

    target_frame(
        &idm,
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
    use crate::profile::SystemStatus;
    use crate::test_support::{target_data, target_request};

    fn resp_body(resp: &[u8], len: usize, command: u8) -> &[u8] {
        request_payload(&resp[TARGET_PREAMBLE..len - TARGET_TRAILER], command).unwrap()
    }

    #[test]
    fn request_system_code_returns_profile_systems() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_REQUEST_SYSTEM_CODE, &target_data(&[]));
        let (resp, len) = request_system_code_response_for(&request, &profile, system).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_SYSTEM_CODE);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(body[9], 1);
        assert_eq!(&body[10..12], &0x0123u16.to_be_bytes());
    }

    #[test]
    fn search_service_code_returns_area_service_then_ffff() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();

        for (index, expected) in [
            (0u16, [0x00u8, 0x00, 0xFE, 0xFF].as_slice()),
            (1u16, [0x09, 0x00].as_slice()),
            (2u16, [0x0B, 0x00].as_slice()),
            (3u16, [0xFF, 0xFF].as_slice()),
        ] {
            let mut extra = [0u8; 2];
            extra.copy_from_slice(&index.to_le_bytes());
            let request = target_request(CMD_SEARCH_SERVICE_CODE, &target_data(&extra));
            let (resp, len) = search_service_code_response_for(&request, system).unwrap();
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
        let system = profile.system(0x0123).unwrap();
        let service = system.service(0x0009).unwrap();
        let block = system.service_blocks(service)[0];
        assert_eq!(block, core::array::from_fn::<u8, 16, _>(|i| i as u8));
    }

    #[test]
    fn write_without_encryption_to_read_only_service_returns_a5() {
        let mut profile = CardProfile::target();
        let mut extra = [0u8; 1 + 2 + 1 + 2 + 16];
        extra[0] = 1; // service count
        extra[1..3].copy_from_slice(&0x000Bu16.to_le_bytes());
        extra[3] = 1; // block count
        extra[4] = 0x80; // 2-byte block element, access mode 0, service order 0
        extra[5] = 0x00; // block number 0
        let request = target_request(CMD_WRITE_WITHOUT_ENCRYPTION, &target_data(&extra));
        let (resp, len) =
            write_without_encryption_response_for(&request, &mut profile, 0x0123).unwrap();
        let body = resp_body(&resp, len, RES_WRITE_WITHOUT_ENCRYPTION);
        assert_eq!(body[9], 1);
        assert_eq!(body[10], STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE);
    }

    #[test]
    fn write_without_encryption_rejects_unknown_and_system_node_services() {
        for (service, expected_sf2) in [
            (0x1234u16, STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE),
            (0xFFFFu16, STATUS_FLAG2_ILLEGAL_SERVICE_CODE),
        ] {
            let mut profile = CardProfile::target();
            let mut extra = [0u8; 1 + 2 + 1 + 2 + 16];
            extra[0] = 1;
            extra[1..3].copy_from_slice(&service.to_le_bytes());
            extra[3] = 1;
            extra[4] = 0x80;
            let request = target_request(CMD_WRITE_WITHOUT_ENCRYPTION, &target_data(&extra));
            let (resp, len) =
                write_without_encryption_response_for(&request, &mut profile, 0x0123).unwrap();
            let body = resp_body(&resp, len, RES_WRITE_WITHOUT_ENCRYPTION);
            assert_eq!(body[9], 1, "service {service:#06X}");
            assert_eq!(body[10], expected_sf2, "service {service:#06X}");
        }

        // A keyed service cannot be written without encryption.
        let mut profile = CardProfile::target();
        for node in profile.systems[0].nodes.iter_mut() {
            if node.code == 0x0009 {
                node.code = 0x0008;
            }
        }
        let mut extra = [0u8; 1 + 2 + 1 + 2 + 16];
        extra[0] = 1;
        extra[1..3].copy_from_slice(&0x0008u16.to_le_bytes());
        extra[3] = 1;
        extra[4] = 0x80;
        let request = target_request(CMD_WRITE_WITHOUT_ENCRYPTION, &target_data(&extra));
        let (resp, len) =
            write_without_encryption_response_for(&request, &mut profile, 0x0123).unwrap();
        let body = resp_body(&resp, len, RES_WRITE_WITHOUT_ENCRYPTION);
        assert_eq!(body[9], 1);
        assert_eq!(body[10], STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE);
    }

    #[test]
    fn request_service_reports_profile_nodes() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let mut extra = std::vec![4];
        for code in [0x000Bu16, 0xFFFF, 0x0000, 0x1234] {
            extra.extend_from_slice(&code.to_le_bytes());
        }
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));
        let (resp, len) = request_service_response_for(&request, system).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_SERVICE);
        assert_eq!(body[9], 4);
        assert_eq!(
            &body[10..18],
            &[0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0xFF, 0xFF]
        );
    }

    #[test]
    fn request_service_rejects_bad_counts_and_foreign_idm() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();

        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&[0]));
        assert!(request_service_response_for(&request, system).is_none());

        let mut extra = std::vec![33];
        extra.extend_from_slice(&[0; 66]);
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));
        assert!(request_service_response_for(&request, system).is_none());

        let mut idm = system.idm;
        idm[7] ^= 0xff;
        let mut data = idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x000Bu16.to_le_bytes());
        let request = target_request(CMD_REQUEST_SERVICE, &data);
        assert!(request_service_response_for(&request, system).is_none());
    }

    #[test]
    fn request_response_reports_mode_zero() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_REQUEST_RESPONSE, &target_data(&[]));
        let (resp, len) = request_response_response_for(&request, system, 0x00).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_RESPONSE);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(body[9], 0x00);

        let mut idm = system.idm;
        idm[7] ^= 0xff;
        let request = target_request(CMD_REQUEST_RESPONSE, &idm);
        assert!(request_response_response_for(&request, system, 0x00).is_none());
    }

    #[test]
    fn reset_mode_reports_ok_and_rejects_foreign_idm() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_RESET_MODE, &target_data(&[0x00, 0x00]));
        let (resp, len) = reset_mode_response_for(&request, system).unwrap();
        let body = resp_body(&resp, len, RES_RESET_MODE);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(&body[9..11], &[0x00, 0x00]);

        // Without the two reserved bytes the packet length is wrong.
        let request = target_request(CMD_RESET_MODE, &target_data(&[]));
        assert!(reset_mode_response_for(&request, system).is_none());

        let mut idm = system.idm;
        idm[7] ^= 0xff;
        let mut data = idm.to_vec();
        data.extend_from_slice(&[0x00, 0x00]);
        let request = target_request(CMD_RESET_MODE, &data);
        assert!(reset_mode_response_for(&request, system).is_none());
    }

    fn profile_with_extended_information() -> CardProfile {
        let mut profile = CardProfile::target();
        let mut status_data = heapless::Vec::new();
        status_data.extend_from_slice(&[0xFC, 0x00]).unwrap();
        profile.systems[0].system_status = Some(SystemStatus {
            flag: 0x00,
            data: status_data,
        });
        let mut information = heapless::Vec::new();
        information
            .extend_from_slice(&[0x32, 0x03, 0x51, 0x06, 0xA1, 0x07, 0x54, 0x00])
            .unwrap();
        profile.product_information = Some(information);
        let mut version = heapless::Vec::new();
        version
            .extend_from_slice(&[0x00, 0x00, 0x85, 0x01, 0x00, 0x85])
            .unwrap();
        profile.specification_version = Some(version);
        profile
    }

    #[test]
    fn get_system_status_returns_profile_status() {
        let profile = profile_with_extended_information();
        let system = profile.system(0x0123).unwrap();
        // Reserved request bytes are ignored.
        let request = target_request(CMD_GET_SYSTEM_STATUS, &target_data(&[0xFF, 0xFF]));
        let (resp, len) = get_system_status_response_for(&request, system).unwrap();
        let body = resp_body(&resp, len, RES_GET_SYSTEM_STATUS);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(&body[9..15], &[0x00, 0x00, 0x00, 0x02, 0xFC, 0x00]);
    }

    #[test]
    fn get_system_status_without_profile_status_is_none() {
        let profile = CardProfile::target();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_GET_SYSTEM_STATUS, &target_data(&[0x00, 0x00]));
        assert!(get_system_status_response_for(&request, system).is_none());
    }

    #[test]
    fn request_product_information_returns_profile_information() {
        let profile = profile_with_extended_information();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_REQUEST_PRODUCT_INFORMATION, &target_data(&[]));
        let (resp, len) = request_product_information_response_for(&request, &profile, system).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_PRODUCT_INFORMATION);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(
            &body[9..],
            &[0x00, 0x00, 0x08, 0x32, 0x03, 0x51, 0x06, 0xA1, 0x07, 0x54, 0x00]
        );
    }

    #[test]
    fn request_specification_version_returns_profile_version() {
        let profile = profile_with_extended_information();
        let system = profile.system(0x0123).unwrap();
        let request = target_request(CMD_REQUEST_SPECIFICATION_VERSION, &target_data(&[0x00, 0x00]));
        let (resp, len) = request_specification_version_response_for(&request, &profile, system).unwrap();
        let body = resp_body(&resp, len, RES_REQUEST_SPECIFICATION_VERSION);
        assert_eq!(&body[1..9], &system.idm);
        assert_eq!(
            &body[9..],
            &[0x00, 0x00, 0x00, 0x00, 0x85, 0x01, 0x00, 0x85]
        );
    }

    #[test]
    fn request_specification_version_rejects_malformed_profile_data() {
        let request = target_request(CMD_REQUEST_SPECIFICATION_VERSION, &target_data(&[0x00, 0x00]));

        // Option count byte disagrees with the stored length.
        let mut profile = profile_with_extended_information();
        profile.specification_version.as_mut().unwrap()[3] = 0x02;
        let system = profile.system(0x0123).unwrap();
        assert!(request_specification_version_response_for(&request, &profile, system).is_none());

        // Basic version lacks the 0x80 marker.
        let mut profile = profile_with_extended_information();
        profile.specification_version.as_mut().unwrap()[2] = 0x05;
        let system = profile.system(0x0123).unwrap();
        assert!(request_specification_version_response_for(&request, &profile, system).is_none());
    }
}
