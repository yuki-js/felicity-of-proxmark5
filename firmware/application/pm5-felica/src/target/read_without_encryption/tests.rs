use super::*;
use crate::command::{CMD_READ_WITHOUT_ENCRYPTION, RES_READ_WITHOUT_ENCRYPTION};
use crate::frame::MAX_FRAME;
use crate::profile::CardProfile;
use crate::target::card::read_without_encryption_response_for;
use crate::test_support::target_request;
use crate::{
    SYSTEM_NODE_CODE, TARGET_IDM, TARGET_PREAMBLE, TARGET_READ_ONLY_BLOCKS, TARGET_READ_WRITE_BLOCKS,
    TARGET_SERVICE_READ_ONLY, TARGET_SERVICE_READ_WRITE, TARGET_SYSTEM_CODE, TARGET_TRAILER,
    crc16_xmodem,
};

fn response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let profile = CardProfile::target();
    let system = profile.system(TARGET_SYSTEM_CODE).unwrap();
    read_without_encryption_response_for(request, system)
}

#[test]
fn read_without_encryption_reads_a_profile_block() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, len) =
        response(&request).expect("read without encryption response");

    assert_eq!(len, TARGET_PREAMBLE + 33 + TARGET_TRAILER);
    assert_eq!(tx[TARGET_PREAMBLE + 2], 0x1d);
    assert_eq!(tx[TARGET_PREAMBLE + 3], RES_READ_WITHOUT_ENCRYPTION);
    assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
    assert_eq!(tx[18], STATUS_FLAG1_OK);
    assert_eq!(tx[19], STATUS_FLAG2_OK);
    assert_eq!(tx[20], 1);
    assert_eq!(&tx[21..37], &TARGET_READ_WRITE_BLOCKS[0]);
    assert_eq!(crc16_xmodem(&tx[8..8 + 31]), 0);
    assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
}

#[test]
fn read_without_encryption_reads_two_and_three_byte_elements() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
    extra.push(2);
    extra.extend_from_slice(&[0x80, 0x01, 0x00, 0x00, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, len) =
        response(&request).expect("read without encryption response");

    assert_eq!(len, TARGET_PREAMBLE + 49 + TARGET_TRAILER);
    assert_eq!(tx[18], STATUS_FLAG1_OK);
    assert_eq!(tx[19], STATUS_FLAG2_OK);
    assert_eq!(tx[20], 2);
    assert_eq!(&tx[21..37], &TARGET_READ_ONLY_BLOCKS[1]);
    assert_eq!(&tx[37..53], &TARGET_READ_ONLY_BLOCKS[0]);
    assert_eq!(crc16_xmodem(&tx[8..8 + 47]), 0);
}

#[test]
fn read_without_encryption_reads_nine_blocks() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
    extra.push(9);
    for block in [0u8, 1, 0, 1, 0, 1, 0, 1, 0] {
        extra.extend_from_slice(&[0x80, block]);
    }
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, len) =
        response(&request).expect("read without encryption response");

    assert_eq!(len, TARGET_PREAMBLE + 161 + TARGET_TRAILER);
    assert_eq!(tx[18], STATUS_FLAG1_OK);
    assert_eq!(tx[19], STATUS_FLAG2_OK);
    assert_eq!(tx[20], 9);
    assert_eq!(&tx[21..37], &TARGET_READ_ONLY_BLOCKS[0]);
    assert_eq!(&tx[149..165], &TARGET_READ_ONLY_BLOCKS[0]);
    assert_eq!(crc16_xmodem(&tx[8..8 + 159]), 0);
}

#[test]
fn read_without_encryption_reports_an_unknown_block() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x80, 0x09]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, len) =
        response(&request).expect("read without encryption response");

    assert_eq!(len, TARGET_PREAMBLE + 16 + TARGET_TRAILER);
    assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0c);
    assert_eq!(tx[TARGET_PREAMBLE + 3], RES_READ_WITHOUT_ENCRYPTION);
    assert_eq!(tx[18], 1);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER);
    assert_eq!(crc16_xmodem(&tx[8..8 + 14]), 0);
    assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
}

#[test]
fn read_without_encryption_reports_an_unknown_service() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&0x0109u16.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, _) =
        response(&request).expect("read without encryption response");

    assert_eq!(tx[18], 1);
    assert_eq!(tx[19], STATUS_FLAG2_SERVICE_NOT_ACCESSIBLE);
}

#[test]
fn read_without_encryption_reports_the_system_node() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&SYSTEM_NODE_CODE.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, _) =
        response(&request).expect("read without encryption response");

    assert_eq!(tx[18], 1);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_SERVICE_CODE);
}

#[test]
fn read_without_encryption_reports_a_bad_access_mode() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x90, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    let (tx, _) =
        response(&request).expect("read without encryption response");

    assert_eq!(tx[18], 1);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
}

#[test]
fn read_without_encryption_reports_out_of_range_counts() {
    let mut too_many_services = TARGET_IDM.to_vec();
    too_many_services.push(17);
    too_many_services.extend_from_slice(&[0; 34]);
    too_many_services.push(1);
    too_many_services.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &too_many_services);
    let (tx, _) =
        response(&request).expect("read without encryption response");
    assert_eq!(tx[18], STATUS_FLAG1_GENERAL);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE);

    let mut too_many_blocks = TARGET_IDM.to_vec();
    too_many_blocks.push(1);
    too_many_blocks.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    too_many_blocks.push(16);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &too_many_blocks);
    let (tx, _) =
        response(&request).expect("read without encryption response");
    assert_eq!(tx[18], STATUS_FLAG1_GENERAL);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);

    let mut bad_service_order = TARGET_IDM.to_vec();
    bad_service_order.push(1);
    bad_service_order.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    bad_service_order.push(1);
    bad_service_order.extend_from_slice(&[0x81, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &bad_service_order);
    let (tx, _) =
        response(&request).expect("read without encryption response");
    assert_eq!(tx[18], 1);
    assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_SERVICE_ORDER);
}

#[test]
fn read_without_encryption_rejects_a_truncated_block_list() {
    let mut extra = TARGET_IDM.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
    extra.push(2);
    extra.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    assert!(response(&request).is_none());
}

#[test]
fn read_without_encryption_rejects_a_foreign_idm() {
    let mut idm = TARGET_IDM;
    idm[3] ^= 0xff;
    let mut extra = idm.to_vec();
    extra.push(1);
    extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
    extra.push(1);
    extra.extend_from_slice(&[0x80, 0x00]);
    let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

    assert!(response(&request).is_none());
}
