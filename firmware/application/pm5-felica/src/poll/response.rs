//! Polling response frame builder.

use crate::command::RES_POLLING;
use crate::crc::crc16_xmodem;

/// Maximum polling response frame with optional request data: sync 2,
/// length 1, response 1, IDm 8, PMm 8, optional 2, CRC 2.
pub const POLL_RESPONSE_MAX_FRAME: usize = 24;
/// Six preamble bytes, the response frame, and two trailing zero bytes.
pub const POLL_RESPONSE_MAX: usize = 32;
/// Preamble length for a polling response.
pub const POLL_RESPONSE_PREAMBLE: usize = 6;
/// Trailing zero bytes that let the FPGA finish the last frame byte.
pub const POLL_RESPONSE_TRAILER: usize = 2;

/// Communication performance for Polling request code 0x02.
/// D0=0x00, D1 bit0=212kbps, bit1=424kbps, bit7=autonomous antenna.
const POLLING_COMMUNICATION_PERFORMANCE: [u8; 2] = [0x00, 0x83];

/// Builds a FeliCa polling response frame.
///
/// The returned slice contains sync, length, response code, IDm, PMm, the
/// optional request data, and CRC. Request code 0x01 returns the selected
/// system code, 0x02 returns the communication performance bytes, and any
/// other code returns no request data.
pub fn poll_response(
    idm: &[u8; 8],
    pmm: &[u8; 8],
    request_code: u8,
    system_code: u16,
) -> ([u8; POLL_RESPONSE_MAX_FRAME], usize) {
    let system_bytes = system_code.to_be_bytes();
    let optional: &[u8] = match request_code {
        0x01 => &system_bytes,
        0x02 => &POLLING_COMMUNICATION_PERFORMANCE,
        _ => &[],
    };
    let len = 18 + optional.len();
    let mut frame = [0u8; POLL_RESPONSE_MAX_FRAME];

    frame[0] = 0xb2;
    frame[1] = 0x4d;
    frame[2] = len as u8;
    frame[3] = RES_POLLING;
    frame[4..12].copy_from_slice(idm);
    frame[12..20].copy_from_slice(pmm);
    frame[20..20 + optional.len()].copy_from_slice(optional);
    let crc = crc16_xmodem(&frame[2..2 + len]);
    frame[2 + len..4 + len].copy_from_slice(&crc.to_be_bytes());

    (frame, 4 + len)
}

/// Builds the complete target transmit buffer: six preamble bytes followed by
/// the polling response frame.
pub fn target_response(
    idm: &[u8; 8],
    pmm: &[u8; 8],
    request_code: u8,
    system_code: u16,
) -> ([u8; POLL_RESPONSE_MAX], usize) {
    let (frame, frame_len) = poll_response(idm, pmm, request_code, system_code);
    let mut tx = [0u8; POLL_RESPONSE_MAX];
    tx[POLL_RESPONSE_PREAMBLE..POLL_RESPONSE_PREAMBLE + frame_len]
        .copy_from_slice(&frame[..frame_len]);
    (
        tx,
        POLL_RESPONSE_PREAMBLE + frame_len + POLL_RESPONSE_TRAILER,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TARGET_IDM, TARGET_PMM, TARGET_SYSTEM_CODE, target_response_frame};

    #[test]
    fn builds_a_poll_response_without_optional_data() {
        let idm = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
        let pmm = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        let (frame, len) = poll_response(&idm, &pmm, 0x00, 0x0123);
        assert_eq!(len, 22);
        assert_eq!(&frame[..4], &[0xb2, 0x4d, 0x12, 0x01]);
        assert_eq!(&frame[4..12], &idm);
        assert_eq!(&frame[12..20], &pmm);
        assert_eq!(crc16_xmodem(&frame[2..22]), 0);
    }

    #[test]
    fn builds_a_poll_response_with_system_code_data() {
        let idm = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
        let pmm = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        let (frame, len) = poll_response(&idm, &pmm, 0x01, 0x0123);
        assert_eq!(len, 24);
        assert_eq!(&frame[2..4], &[0x14, 0x01]);
        assert_eq!(&frame[20..22], &[0x01, 0x23]);
        assert_eq!(crc16_xmodem(&frame[2..24]), 0);
    }

    #[test]
    fn builds_a_poll_response_with_communication_performance() {
        let idm = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
        let pmm = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        let (frame, len) = poll_response(&idm, &pmm, 0x02, 0x0123);
        assert_eq!(len, 24);
        assert_eq!(&frame[2..4], &[0x14, 0x01]);
        assert_eq!(&frame[20..22], &[0x00, 0x83]);
        assert_eq!(crc16_xmodem(&frame[2..24]), 0);
    }

    #[test]
    fn target_response_has_the_preamble() {
        let idm = [0; 8];
        let pmm = [0; 8];
        let (tx, len) = target_response(&idm, &pmm, 0x00, 0xffff);
        assert_eq!(len, 30);
        assert_eq!(&tx[..6], &[0; 6]);
        assert_eq!(&tx[6..8], &[0xb2, 0x4d]);
        assert_eq!(&tx[len - 2..len], &[0, 0]);
    }

    #[test]
    fn target_frame_wrapper_matches_the_polling_api() {
        for request_code in [0x00, 0x01, 0x02, 0x03] {
            let (expected, expected_len) =
                target_response(&TARGET_IDM, &TARGET_PMM, request_code, TARGET_SYSTEM_CODE);
            let (frame, frame_len) =
                poll_response(&TARGET_IDM, &TARGET_PMM, request_code, TARGET_SYSTEM_CODE);
            let (actual, actual_len) =
                target_response_frame(&frame[..frame_len]).expect("wrapped polling frame");

            assert_eq!(expected_len, actual_len, "request code {request_code:#04x}");
            assert_eq!(
                &expected[..expected_len],
                &actual[..actual_len],
                "request code {request_code:#04x}"
            );
        }
    }
}
