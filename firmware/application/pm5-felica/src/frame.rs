//! FeliCa frame envelope: sync, length, IDm, response code, and CRC.
//!
//! This is the concrete FeliCa framing. It is not a generic NFC frame.

use crate::crc::crc16_xmodem;

/// Maximum frame buffer size, including the target preamble and trailer
/// when present: sync, length, data, and CRC fit inside this bound.
pub const MAX_FRAME: usize = 272;
/// FeliCa sync pattern.
pub const SYNC: u16 = 0xb24d;

/// Preamble bytes before a target response frame.
pub const TARGET_PREAMBLE: usize = 6;
/// Trailing zero bytes after a target response frame.
pub const TARGET_TRAILER: usize = 2;
/// Frame bytes with no response data: sync 2, length 1, response code 1,
/// IDm 8, and CRC 2.
pub const TARGET_FRAME_OVERHEAD: usize = 14;
/// Maximum response data that fits in one target frame, also bounded by the
/// one-byte LEN field (`data.len() + 10` must fit in a `u8`).
pub const TARGET_MAX_DATA: usize =
    if MAX_FRAME - TARGET_PREAMBLE - TARGET_TRAILER - TARGET_FRAME_OVERHEAD < 0xFF - 10 {
        MAX_FRAME - TARGET_PREAMBLE - TARGET_TRAILER - TARGET_FRAME_OVERHEAD
    } else {
        0xFF - 10
    };

/// Writes one FeliCa response frame at `offset`.
///
/// The frame is sync, length, response code, IDm, `data`, and CRC. LEN is the
/// Packet Data length plus one (U-MAN 2.2 Table 2-2), so the length byte is
/// `data.len() + 10`: the response code, the eight IDm bytes, the data, and the
/// length byte itself. The CRC covers the length byte through the data.
fn write_frame(
    out: &mut [u8; MAX_FRAME],
    offset: usize,
    idm: &[u8; 8],
    response_code: u8,
    data: &[u8],
) -> Option<usize> {
    let length = 10usize.checked_add(data.len())?;
    if length > u8::MAX as usize {
        return None;
    }
    let frame_len = length + 4;
    if offset + frame_len > MAX_FRAME {
        return None;
    }

    out[offset] = 0xb2;
    out[offset + 1] = 0x4d;
    out[offset + 2] = length as u8;
    out[offset + 3] = response_code;
    out[offset + 4..offset + 12].copy_from_slice(idm);
    out[offset + 12..offset + 12 + data.len()].copy_from_slice(data);
    let crc = crc16_xmodem(&out[offset + 2..offset + 2 + length]);
    out[offset + 2 + length..offset + 4 + length].copy_from_slice(&crc.to_be_bytes());
    Some(frame_len)
}

/// Builds a bare FeliCa response frame: sync, length, response code, IDm,
/// `data`, and CRC.
///
/// This is the frame builder behind [`target_frame`]; it is public so tests
/// and diagnostics can inspect the frame without the preamble and trailer.
pub fn response_frame(
    idm: &[u8; 8],
    response_code: u8,
    data: &[u8],
) -> Option<([u8; MAX_FRAME], usize)> {
    let mut frame = [0u8; MAX_FRAME];
    let len = write_frame(&mut frame, 0, idm, response_code, data)?;
    Some((frame, len))
}

/// Wraps a bare response frame in the six-byte preamble and the two trailing
/// zero bytes that the SSC/FeliCa target path needs.
pub fn target_response_frame(frame: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let total = TARGET_PREAMBLE
        .checked_add(frame.len())?
        .checked_add(TARGET_TRAILER)?;
    if total > MAX_FRAME {
        return None;
    }
    let mut tx = [0u8; MAX_FRAME];
    tx[TARGET_PREAMBLE..TARGET_PREAMBLE + frame.len()].copy_from_slice(frame);
    Some((tx, total))
}

/// Builds a complete target transmit buffer for a non-Polling response.
///
/// The result starts with six preamble bytes and ends with two zero trailer
/// bytes. `response_code` is the FeliCa response code and `data` is the
/// response data after the IDm. The maximum accepted data length is
/// [`TARGET_MAX_DATA`].
pub fn target_frame(
    idm: &[u8; 8],
    response_code: u8,
    data: &[u8],
) -> Option<([u8; MAX_FRAME], usize)> {
    let mut tx = [0u8; MAX_FRAME];
    let frame_len = write_frame(&mut tx, TARGET_PREAMBLE, idm, response_code, data)?;
    let total = TARGET_PREAMBLE + frame_len + TARGET_TRAILER;
    if total > MAX_FRAME {
        return None;
    }
    Some((tx, total))
}

/// Builds a complete target transmit buffer for a response without an IDm.
///
/// Authentication2 uses this form: sync, length, response code, encrypted
/// payload, and CRC.
pub fn target_frame_no_idm(
    response_code: u8,
    data: &[u8],
) -> Option<([u8; MAX_FRAME], usize)> {
    let length = 2usize.checked_add(data.len())?;
    if length > u8::MAX as usize {
        return None;
    }
    let frame_len = length + 4;
    let total = TARGET_PREAMBLE
        .checked_add(frame_len)?
        .checked_add(TARGET_TRAILER)?;
    if total > MAX_FRAME {
        return None;
    }
    let mut tx = [0u8; MAX_FRAME];
    let offset = TARGET_PREAMBLE;
    tx[offset] = 0xb2;
    tx[offset + 1] = 0x4d;
    tx[offset + 2] = length as u8;
    tx[offset + 3] = response_code;
    tx[offset + 4..offset + 4 + data.len()].copy_from_slice(data);
    let crc = crc16_xmodem(&tx[offset + 2..offset + 4 + data.len()]);
    tx[offset + 4 + data.len()..offset + 4 + data.len() + 2]
        .copy_from_slice(&crc.to_be_bytes());
    Some((tx, total))
}

/// Returns the command-and-data part of a request frame.
///
/// A request frame is sync, length, command-and-data, and CRC. The length byte
/// is the command-and-data length plus one, so the total is `length + 4`.
pub(crate) fn request_payload(frame: &[u8], command: u8) -> Option<&[u8]> {
    if frame.len() < 6 || frame[0] != 0xb2 || frame[1] != 0x4d || frame[3] != command {
        return None;
    }
    let length = frame[2] as usize;
    if length + 4 != frame.len() {
        return None;
    }
    Some(&frame[3..frame.len() - 2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RES_READ_WITHOUT_ENCRYPTION, RES_REQUEST_RESPONSE, TARGET_IDM, TARGET_MODE};

    #[test]
    fn response_frame_has_length_crc_and_no_preamble() {
        let (frame, len) = response_frame(&TARGET_IDM, RES_REQUEST_RESPONSE, &[TARGET_MODE])
            .expect("response frame");

        assert_eq!(len, 15);
        assert_eq!(&frame[..4], &[0xb2, 0x4d, 0x0b, RES_REQUEST_RESPONSE]);
        assert_eq!(&frame[4..12], &TARGET_IDM);
        assert_eq!(frame[12], TARGET_MODE);
        assert_eq!(crc16_xmodem(&frame[2..len]), 0);
    }

    #[test]
    fn target_frame_has_the_preamble_and_trailer() {
        let (tx, len) =
            target_frame(&TARGET_IDM, RES_REQUEST_RESPONSE, &[TARGET_MODE]).expect("target frame");

        assert_eq!(len, TARGET_PREAMBLE + 15 + TARGET_TRAILER);
        assert_eq!(&tx[..TARGET_PREAMBLE], &[0; TARGET_PREAMBLE]);
        assert_eq!(&tx[TARGET_PREAMBLE..TARGET_PREAMBLE + 2], &[0xb2, 0x4d]);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0b);
        assert_eq!(tx[TARGET_PREAMBLE + 3], RES_REQUEST_RESPONSE);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], TARGET_MODE);
        assert_eq!(
            &tx[TARGET_PREAMBLE..TARGET_PREAMBLE + 15],
            &[
                0xb2, 0x4d, 0x0b, 0x05, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x00, 0x69,
                0xc7,
            ]
        );
        assert_eq!(crc16_xmodem(&tx[8..8 + 13]), 0);
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn target_frame_rejects_data_that_does_not_fit() {
        let max = [0u8; TARGET_MAX_DATA];
        assert!(target_frame(&TARGET_IDM, RES_READ_WITHOUT_ENCRYPTION, &max).is_some());

        let over = [0u8; TARGET_MAX_DATA + 1];
        assert!(target_frame(&TARGET_IDM, RES_READ_WITHOUT_ENCRYPTION, &over).is_none());
    }
}
