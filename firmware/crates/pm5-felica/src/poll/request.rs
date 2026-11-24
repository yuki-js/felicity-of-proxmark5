//! Polling request frame builder and parser.

use super::{POLL_FRAME_LEN, POLL_REQUEST_LEN};
use crate::command::CMD_POLLING;
use crate::crc::crc16_xmodem;
use crate::parser::{FelicaParser, State};

/// Returns true when a Polling system code names `system`.
///
/// A `0xFF` byte in the request is a wildcard, as in U-MAN 4.3.1. A card
/// responds to a specific system code only when both bytes match.
pub fn polling_system_matches(request: u16, system: u16) -> bool {
    let request = request.to_be_bytes();
    let system = system.to_be_bytes();
    (request[0] == 0xff || request[0] == system[0])
        && (request[1] == 0xff || request[1] == system[1])
}

/// Builds the 10-byte FeliCa polling frame for `system_code`.
///
/// The length byte, command, system code, request code, timeslot, and CRC are
/// included. The caller adds the preamble and trailing zeros with
/// [`poll_request`] or sends this frame directly.
pub fn poll_frame(system_code: u16, timeslot: u8) -> [u8; POLL_FRAME_LEN] {
    let mut frame = [0u8; POLL_FRAME_LEN];
    frame[0] = 0xb2;
    frame[1] = 0x4d;
    frame[2] = 0x06;
    frame[3] = CMD_POLLING;
    frame[4..6].copy_from_slice(&system_code.to_be_bytes());
    frame[6] = 0x00;
    frame[7] = timeslot;
    let crc = crc16_xmodem(&frame[2..8]);
    frame[8..10].copy_from_slice(&crc.to_be_bytes());
    frame
}

/// Builds the complete reader request: six `0x00` preamble bytes, the
/// polling frame, and two trailing `0x00` bytes.
pub fn poll_request(system_code: u16, timeslot: u8) -> [u8; POLL_REQUEST_LEN] {
    let mut request = [0u8; POLL_REQUEST_LEN];
    request[6..16].copy_from_slice(&poll_frame(system_code, timeslot));
    request
}

/// A parsed FeliCa polling request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollRequest {
    /// Requested system code. Each `0xFF` byte is a wildcard.
    pub system_code: u16,
    /// 0x00 = no request data, 0x01 = system code, 0x02 = performance.
    pub request_code: u8,
    /// Maximum number of time slots granted by the reader.
    pub max_slots: u8,
}

/// Parses one raw SSC stream for a polling request.
///
/// The stream is the FPGA's LSB-first demodulated byte stream. The parser
/// accepts a bit-shifted sync in either polarity and requires a valid CRC.
pub fn parse_poll_request(raw: &[u8]) -> Option<PollRequest> {
    let mut parser = FelicaParser::new();
    let mut started = false;

    for &value in raw {
        if !started {
            if value == 0 {
                continue;
            }
            started = true;
        }

        parser.feed(value);

        if parser.state() == State::Full {
            if parser.crc_ok()
                && parser.len() == POLL_FRAME_LEN as u16
                && parser.frame()[3] == CMD_POLLING
            {
                return Some(PollRequest {
                    system_code: u16::from_be_bytes([parser.frame()[4], parser.frame()[5]]),
                    request_code: parser.frame()[6],
                    max_slots: parser.frame()[7],
                });
            }
            parser.reset();
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TARGET_SYSTEM_CODE;
    use crate::test_support::reversed;

    #[test]
    fn poll_request_matches_the_wire() {
        assert_eq!(
            poll_request(0xffff, 0),
            [
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xb2, 0x4d, 0x06, 0x00, 0xff, 0xff, 0x00, 0x00,
                0x09, 0x21, 0x00, 0x00,
            ]
        );
    }

    #[test]
    fn parses_a_poll_request_from_the_reversed_stream() {
        let frame = poll_frame(0xffff, 0);
        let mut raw: std::vec::Vec<u8> = frame.iter().map(|&b| reversed(b)).collect();
        raw.push(0);
        let request = parse_poll_request(&raw).expect("poll request");
        assert_eq!(request.system_code, 0xffff);
        assert_eq!(request.request_code, 0x00);
        assert_eq!(request.max_slots, 0x00);
    }

    #[test]
    fn polling_system_matching_accepts_wildcards_and_the_profile() {
        assert!(polling_system_matches(0xffff, TARGET_SYSTEM_CODE));
        assert!(polling_system_matches(0x01ff, TARGET_SYSTEM_CODE));
        assert!(polling_system_matches(0xff23, TARGET_SYSTEM_CODE));
        assert!(polling_system_matches(
            TARGET_SYSTEM_CODE,
            TARGET_SYSTEM_CODE
        ));
        assert!(!polling_system_matches(0x0003, TARGET_SYSTEM_CODE));
        assert!(!polling_system_matches(0x0124, TARGET_SYSTEM_CODE));
    }
}
