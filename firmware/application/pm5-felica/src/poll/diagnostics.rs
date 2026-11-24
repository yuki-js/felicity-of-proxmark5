//! Polling capture parser and diagnostics.

use super::POLL_RESPONSE_LEN;
use crate::command::RES_POLLING;
use crate::parser::{FelicaParser, State};

/// Number of raw SSC bytes kept for diagnostics.
pub const RAW_DIAG_LEN: usize = 16;

/// Result of one polling capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollResult {
    /// 0 = success, 1 = no/invalid response, 2 = hardware setup error.
    pub status: u8,
    /// Last parser state.
    pub state: u8,
    /// Frame length from the length byte plus 4, or 0.
    pub len: u16,
    /// True when the CRC checked out.
    pub crc_ok: bool,
    /// Number of valid bytes in `raw`.
    pub raw_len: u8,
    /// First raw SSC bytes from the first non-zero sample.
    pub raw: [u8; RAW_DIAG_LEN],
    /// Card IDm, zero when no valid response was parsed.
    pub idm: [u8; 8],
    /// Card PMm, zero when no valid response was parsed.
    pub pmm: [u8; 8],
}

impl Default for PollResult {
    fn default() -> Self {
        Self {
            status: 1,
            state: State::Unsynced.as_u8(),
            len: 0,
            crc_ok: false,
            raw_len: 0,
            raw: [0; RAW_DIAG_LEN],
            idm: [0; 8],
            pmm: [0; 8],
        }
    }
}

impl PollResult {
    /// Builds the diagnostic result for a local FPGA or SPI setup failure.
    pub fn hardware_error() -> Self {
        let mut result = Self::default();
        result.status = 2;
        result
    }
}

/// Parses one captured raw SSC stream and returns the polling diagnostics.
///
/// The parser skips leading zeros, accepts a bit-shifted sync in either
/// polarity, and ignores false syncs whose length or command is not a
/// polling response.
pub fn parse_poll(raw: &[u8]) -> PollResult {
    let mut parser = FelicaParser::new();
    let mut result = PollResult::default();
    let mut last_full: Option<(u16, bool)> = None;
    let mut started = false;

    for &value in raw {
        if !started {
            if value == 0 {
                continue;
            }
            started = true;
        }

        if result.raw_len < RAW_DIAG_LEN as u8 {
            result.raw[result.raw_len as usize] = value;
            result.raw_len += 1;
        }

        parser.feed(value);

        if parser.state() == State::GetData
            && (parser.len() != POLL_RESPONSE_LEN as u16
                || (parser.pos_cnt() >= 4 && parser.frame()[3] != RES_POLLING))
        {
            parser.reset();
            continue;
        }

        if parser.state() == State::Full {
            last_full = Some((parser.len(), parser.crc_ok()));
            let valid = parser.crc_ok()
                && parser.len() == POLL_RESPONSE_LEN as u16
                && parser.frame()[3] == RES_POLLING;
            if valid {
                result.status = 0;
                result.state = State::Full.as_u8();
                result.len = parser.len();
                result.crc_ok = true;
                result.idm.copy_from_slice(&parser.frame()[4..12]);
                result.pmm.copy_from_slice(&parser.frame()[12..20]);
                return result;
            }
            parser.reset();
        }
    }

    if let Some((len, crc_ok)) = last_full {
        result.state = State::Full.as_u8();
        result.len = len;
        result.crc_ok = crc_ok;
    } else {
        result.state = parser.state().as_u8();
        result.len = parser.len();
        result.crc_ok = parser.crc_ok();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{GOLDEN, raw_stream, shift_bits};

    #[test]
    fn parses_the_tsukuba_card() {
        let result = parse_poll(&raw_stream(&GOLDEN));
        assert_eq!(result.status, 0);
        assert_eq!(result.state, State::Full.as_u8());
        assert_eq!(result.len, 22);
        assert!(result.crc_ok);
        assert_eq!(result.idm, [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]);
        assert_eq!(result.pmm, [0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff]);
    }

    #[test]
    fn parses_a_live_poll_window() {
        // First 32 bytes of the live SSC window returned by ssc-test poll.
        let raw = [
            0xf8, 0xff, 0xff, 0xff, 0xff, 0xff, 0x6f, 0x92, 0x45, 0x02, 0x04, 0x44, 0x06, 0x06,
            0x38, 0x22, 0x26, 0x03, 0x06, 0x66, 0x12, 0x0a, 0x0a, 0x12, 0xaf, 0xfa, 0x07, 0xca,
            0x0e, 0x00, 0x00, 0x00,
        ];
        let result = parse_poll(&raw);
        assert_eq!(result.status, 0);
        assert_eq!(result.len, 22);
        assert!(result.crc_ok);
        assert_eq!(result.idm, [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]);
        assert_eq!(result.pmm, [0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff]);
    }

    #[test]
    fn parses_an_inverted_stream() {
        let raw: std::vec::Vec<u8> = raw_stream(&GOLDEN)
            .into_iter()
            .map(|value| !value)
            .collect();
        let result = parse_poll(&raw);
        assert_eq!(result.status, 0);
        assert_eq!(result.idm, [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]);
    }

    #[test]
    fn parses_a_bit_shifted_stream() {
        for shift in [1usize, 3, 7] {
            let raw = shift_bits(&raw_stream(&GOLDEN), shift);
            let result = parse_poll(&raw);
            assert_eq!(result.status, 0, "shift {shift}");
            assert_eq!(result.idm, [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]);
        }
    }

    #[test]
    fn recovers_from_a_false_sync() {
        let false_frame = [0xb2, 0x4d, 0x06, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
        let mut raw = raw_stream(&false_frame);
        raw.extend(raw_stream(&GOLDEN));
        let result = parse_poll(&raw);
        assert_eq!(result.status, 0);
        assert_eq!(result.idm, [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]);
    }

    #[test]
    fn rejects_a_bad_crc() {
        let mut frame = GOLDEN;
        frame[8] ^= 0x01;
        let result = parse_poll(&raw_stream(&frame));
        assert_eq!(result.status, 1);
        assert_eq!(result.state, State::Full.as_u8());
        assert_eq!(result.len, 22);
        assert!(!result.crc_ok);
    }

    #[test]
    fn no_card_is_unsynced() {
        let result = parse_poll(&[0; 512]);
        assert_eq!(result.status, 1);
        assert_eq!(result.state, State::Unsynced.as_u8());
        assert_eq!(result.len, 0);
        assert_eq!(result.raw_len, 0);
    }
}
