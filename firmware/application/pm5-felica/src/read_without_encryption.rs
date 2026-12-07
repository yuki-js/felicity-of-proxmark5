//! Read Without Encryption request builder and response parser (U-MAN 4.4.5).

use crate::command::{CMD_READ_WITHOUT_ENCRYPTION, RES_READ_WITHOUT_ENCRYPTION};
use crate::frame::{MAX_FRAME, request_payload, target_frame};

/// Parsed Read Without Encryption response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadWithoutEncryptionResponse {
    /// Status Flag1 (U-MAN 4.5.1).
    pub status_flag1: u8,
    /// Status Flag2 (U-MAN Table 4-11/4-12).
    pub status_flag2: u8,
    /// Number of blocks in a successful response.
    pub block_count: u8,
    /// Block data in response order. Only the first `block_count` entries are
    /// valid when the response is successful.
    pub blocks: [[u8; 16]; MAX_READ_BLOCKS],
}

/// Maximum Number of Block in a Read Without Encryption response.
pub const MAX_READ_BLOCKS: usize = 8;

/// Builds a Read Without Encryption request frame.
///
/// `service_code` is the Service Code to read. `block_numbers` lists the
/// block numbers in request order; each is encoded as a two-byte Block List
/// Element with Access Mode `000b` and Service Code List Order `0`.
///
/// Returns the complete target transmit buffer (preamble, frame, trailer) and
/// its length.
pub fn read_without_encryption_request(
    idm: &[u8; 8],
    service_code: u16,
    block_numbers: &[u16],
) -> Option<([u8; MAX_FRAME], usize)> {
    if block_numbers.is_empty() || block_numbers.len() > MAX_READ_BLOCKS {
        return None;
    }

    // Command data after IDm: Number of Service(1) + Service Code List(2) +
    // Number of Block(1) + Block List(2*n or 3*n).
    let mut data = [0u8; 1 + 2 + 1 + 3 * MAX_READ_BLOCKS];
    data[0] = 1; // number of service
    data[1..3].copy_from_slice(&service_code.to_le_bytes());
    data[3] = block_numbers.len() as u8;
    let mut offset = 4;
    for &block_number in block_numbers {
        if block_number > u8::MAX as u16 {
            // 3-byte block list element: D0 has b7=0, access mode 000, order 0
            data[offset] = 0x00;
            data[offset + 1..offset + 3].copy_from_slice(&block_number.to_le_bytes());
            offset += 3;
        } else {
            // 2-byte block list element: D0 has b7=1, access mode 000, order 0
            data[offset] = 0x80;
            data[offset + 1] = block_number as u8;
            offset += 2;
        }
    }

    target_frame(idm, CMD_READ_WITHOUT_ENCRYPTION, &data[..offset])
}

/// Parses a Read Without Encryption response frame.
///
/// `frame` is a complete FeliCa frame (sync, length, response code, IDm, data,
/// CRC). Returns `None` when the frame is not a well-formed Read Without
/// Encryption response.
pub fn parse_read_without_encryption_response(
    frame: &[u8],
) -> Option<ReadWithoutEncryptionResponse> {
    let payload = request_payload(frame, RES_READ_WITHOUT_ENCRYPTION)?;
    // payload = response code (1) + IDm (8) + status1 (1) + status2 (1) [+ block_count (1) + blocks]
    if payload.len() < 11 {
        return None;
    }
    let status_flag1 = payload[9];
    let status_flag2 = payload[10];

    if status_flag1 != 0x00 || status_flag2 != 0x00 {
        return Some(ReadWithoutEncryptionResponse {
            status_flag1,
            status_flag2,
            block_count: 0,
            blocks: [[0u8; 16]; MAX_READ_BLOCKS],
        });
    }

    if payload.len() < 12 {
        return None;
    }
    let block_count = payload[11] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return None;
    }
    let expected = 12 + block_count * 16;
    if payload.len() != expected {
        return None;
    }

    let mut blocks = [[0u8; 16]; MAX_READ_BLOCKS];
    for (i, block) in blocks.iter_mut().take(block_count).enumerate() {
        let start = 12 + i * 16;
        block.copy_from_slice(&payload[start..start + 16]);
    }

    Some(ReadWithoutEncryptionResponse {
        status_flag1,
        status_flag2,
        block_count: block_count as u8,
        blocks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::request_payload as frame_payload;
    use crate::test_support::target_request;
    use crate::{
        CMD_READ_WITHOUT_ENCRYPTION, TARGET_IDM, TARGET_PREAMBLE, TARGET_TRAILER, crc16_xmodem,
    };

    #[test]
    fn builds_read_request_for_single_block() {
        let (tx, len) =
            read_without_encryption_request(&TARGET_IDM, 0x000b, &[0]).expect("request");
        // data after IDm = 1(num svc)+2(svc)+1(num block)+2(block) = 6
        // length = 10 + 6 = 16, frame = 20, total = 28
        assert_eq!(len, TARGET_PREAMBLE + 20 + TARGET_TRAILER);
        assert_eq!(&tx[TARGET_PREAMBLE..TARGET_PREAMBLE + 2], &[0xb2, 0x4d]);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 16);
        assert_eq!(tx[TARGET_PREAMBLE + 3], CMD_READ_WITHOUT_ENCRYPTION);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], 1); // number of service
        assert_eq!(
            &tx[TARGET_PREAMBLE + 13..TARGET_PREAMBLE + 15],
            &[0x0b, 0x00]
        );
        assert_eq!(tx[TARGET_PREAMBLE + 15], 1); // number of block
        assert_eq!(
            &tx[TARGET_PREAMBLE + 16..TARGET_PREAMBLE + 18],
            &[0x80, 0x00]
        );
        assert_eq!(
            crc16_xmodem(&tx[TARGET_PREAMBLE + 2..TARGET_PREAMBLE + 4 + 16]),
            0
        );
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn builds_read_request_for_multiple_blocks() {
        let (tx, len) =
            read_without_encryption_request(&TARGET_IDM, 0x0009, &[0, 1, 2]).expect("request");
        // data after IDm = 1+2+1+6 = 10, length = 20, frame = 24, total = 32
        assert_eq!(len, TARGET_PREAMBLE + 24 + TARGET_TRAILER);
        assert_eq!(tx[TARGET_PREAMBLE + 15], 3);
        assert_eq!(
            &tx[TARGET_PREAMBLE + 16..TARGET_PREAMBLE + 18],
            &[0x80, 0x00]
        );
        assert_eq!(
            &tx[TARGET_PREAMBLE + 18..TARGET_PREAMBLE + 20],
            &[0x80, 0x01]
        );
        assert_eq!(
            &tx[TARGET_PREAMBLE + 20..TARGET_PREAMBLE + 22],
            &[0x80, 0x02]
        );
    }

    #[test]
    fn rejects_empty_or_too_many_blocks() {
        assert!(read_without_encryption_request(&TARGET_IDM, 0x000b, &[]).is_none());
        assert!(
            read_without_encryption_request(&TARGET_IDM, 0x000b, &[0, 1, 2, 3, 4, 5, 6, 7, 8])
                .is_none()
        );
    }

    #[test]
    fn parses_success_response() {
        // payload = cmd(1)+idm(8)+status1(1)+status2(1)+block_count(1)+block(16) = 28
        // length byte = payload + 1 = 29, frame = length + 4 = 33
        let mut frame = [0u8; 64];
        frame[0] = 0xb2;
        frame[1] = 0x4d;
        frame[2] = 29;
        frame[3] = RES_READ_WITHOUT_ENCRYPTION;
        frame[4..12].copy_from_slice(&TARGET_IDM);
        frame[12] = 0x00;
        frame[13] = 0x00;
        frame[14] = 1;
        for i in 0..16u8 {
            frame[15 + i as usize] = i;
        }
        let crc = crc16_xmodem(&frame[2..31]);
        frame[31..33].copy_from_slice(&crc.to_be_bytes());
        let resp = parse_read_without_encryption_response(&frame[..33]).expect("parsed");
        assert_eq!(resp.status_flag1, 0x00);
        assert_eq!(resp.status_flag2, 0x00);
        assert_eq!(resp.block_count, 1);
        let expected: [u8; 16] = core::array::from_fn(|i| i as u8);
        assert_eq!(resp.blocks[0], expected);
    }

    #[test]
    fn parses_error_response() {
        let mut frame = [0u8; 16];
        frame[0] = 0xb2;
        frame[1] = 0x4d;
        frame[2] = 12; // cmd+idm+status1+status2 = 11, +1 for length = 12
        frame[3] = RES_READ_WITHOUT_ENCRYPTION;
        frame[4..12].copy_from_slice(&TARGET_IDM);
        frame[12] = 0xff;
        frame[13] = 0xa1;
        let crc = crc16_xmodem(&frame[2..14]);
        frame[14..16].copy_from_slice(&crc.to_be_bytes());
        let resp = parse_read_without_encryption_response(&frame[..16]).expect("parsed");
        assert_eq!(resp.status_flag1, 0xff);
        assert_eq!(resp.status_flag2, 0xa1);
        assert_eq!(resp.block_count, 0);
    }

    #[test]
    fn round_trips_through_target_response() {
        // Use the target-side response builder to create a response, then parse it.
        use crate::profile::CardProfile;
        use crate::read_without_encryption_response_for;
        let mut extra = TARGET_IDM.to_vec();
        extra.push(1);
        extra.extend_from_slice(&0x000bu16.to_le_bytes());
        extra.push(1);
        extra.extend_from_slice(&[0x80, 0x00]);
        let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);
        let profile = CardProfile::target();
        let system = profile.system(crate::TARGET_SYSTEM_CODE).unwrap();
        let (tx, len) = read_without_encryption_response_for(&request, system).expect("response");
        // tx has preamble+frame+trailer; extract the bare frame
        let frame = &tx[TARGET_PREAMBLE..len - TARGET_TRAILER];
        let resp = parse_read_without_encryption_response(frame).expect("parsed");
        assert_eq!(resp.status_flag1, 0x00);
        assert_eq!(resp.status_flag2, 0x00);
        assert_eq!(resp.block_count, 1);
    }

    #[test]
    fn rejects_malformed_frame() {
        assert!(parse_read_without_encryption_response(&[]).is_none());
        let mut frame = [0u8; 16];
        frame[0] = 0xb2;
        frame[1] = 0x4d;
        frame[2] = 12;
        frame[3] = RES_READ_WITHOUT_ENCRYPTION;
        frame[4..12].copy_from_slice(&TARGET_IDM);
        frame[12] = 0x00;
        frame[13] = 0x00;
        // missing block_count/data but claims success - length says 12 bytes payload, so payload len 12 means frame 16 bytes, but success needs block_count
        let crc = crc16_xmodem(&frame[2..14]);
        frame[14..16].copy_from_slice(&crc.to_be_bytes());
        assert!(parse_read_without_encryption_response(&frame[..16]).is_none());
    }
}
