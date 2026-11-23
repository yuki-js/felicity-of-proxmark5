//! FeliCa polling request, response, and session policy.

use super::crc::{check_crc, crc16_xmodem};
use super::frame::{Parser, State};

/// Length of a polling request frame.
pub const POLL_REQUEST_LEN: usize = 10;
/// Length of a polling response frame.
pub const POLL_RESPONSE_LEN: usize = 22;
/// Polling request command.
pub const POLL_COMMAND: u8 = 0x00;
/// Polling response command.
pub const POLL_RESPONSE: u8 = 0x01;
/// Number of raw demodulator bytes kept for diagnostics.
pub const RAW_SAMPLE_LEN: usize = 16;

/// Builds a polling request for `system_code` at timeslot 0.
pub fn build_poll(system_code: u16) -> [u8; POLL_REQUEST_LEN] {
    let mut poll = [
        0xb2,
        0x4d,
        0x06,
        POLL_COMMAND,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
    ];
    poll[4] = (system_code >> 8) as u8;
    poll[5] = system_code as u8;
    let crc = crc16_xmodem(&poll[2..8]);
    poll[8] = (crc >> 8) as u8;
    poll[9] = crc as u8;
    poll
}

/// One polling response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollResponse {
    /// Card identifier.
    pub idm: [u8; 8],
    /// Card parameters.
    pub pmm: [u8; 8],
}

/// Validates and parses a polling response frame.
pub fn parse_poll_response(frame: &[u8]) -> Option<PollResponse> {
    if frame.len() != POLL_RESPONSE_LEN {
        return None;
    }
    if frame[2] as usize != POLL_RESPONSE_LEN - 4 {
        return None;
    }
    if frame[3] != POLL_RESPONSE {
        return None;
    }
    if !check_crc(&frame[2..]) {
        return None;
    }

    let mut idm = [0u8; 8];
    let mut pmm = [0u8; 8];
    idm.copy_from_slice(&frame[4..12]);
    pmm.copy_from_slice(&frame[12..20]);
    Some(PollResponse { idm, pmm })
}

/// Diagnostics matching the host `FELICA_POLL` response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollDiagnostics {
    /// 0 success, 1 no or invalid response, 2 local hardware error.
    pub status: u8,
    /// Parser state at the end of the exchange.
    pub state: State,
    /// Frame length of the last complete frame, or the current length.
    pub len: u16,
    /// CRC result of the last complete frame.
    pub crc_ok: bool,
    /// Number of valid bytes in `raw`.
    pub raw_len: u8,
    /// Raw demodulator sample from the first non-zero byte.
    pub raw: [u8; RAW_SAMPLE_LEN],
    /// Card identifier on success.
    pub idm: [u8; 8],
    /// Card parameters on success.
    pub pmm: [u8; 8],
}

/// Polling session around [`Parser`].
///
/// Feed bytes as the SSC delivers them. The session returns the response as
/// soon as a valid polling frame arrives. On timeout, call [`diagnostics`]
/// to retain the last complete frame's state, length, CRC, and raw sample.
#[derive(Debug, Clone)]
pub struct PollSession {
    parser: Parser,
    raw: [u8; RAW_SAMPLE_LEN],
    raw_len: u8,
    started: bool,
    last_full: Option<(State, u16, bool)>,
    response: Option<PollResponse>,
}

impl Default for PollSession {
    fn default() -> Self {
        Self::new()
    }
}

impl PollSession {
    /// Creates an empty polling session.
    pub const fn new() -> Self {
        Self {
            parser: Parser::new(),
            raw: [0; RAW_SAMPLE_LEN],
            raw_len: 0,
            started: false,
            last_full: None,
            response: None,
        }
    }

    /// Feeds one demodulated byte and returns a response when one is valid.
    pub fn feed(&mut self, byte: u8) -> Option<PollResponse> {
        if !self.started {
            if byte == 0 {
                return None;
            }
            self.started = true;
        }

        if (self.raw_len as usize) < RAW_SAMPLE_LEN {
            self.raw[self.raw_len as usize] = byte;
            self.raw_len += 1;
        }

        self.parser.feed(byte);

        if self.parser.state() == State::GetData {
            if self.parser.len() != POLL_RESPONSE_LEN as u16 {
                self.parser.reset();
                return None;
            }
            let received = self.parser.received();
            if received.len() >= 4 && received[3] != POLL_RESPONSE {
                self.parser.reset();
                return None;
            }
        }

        if self.parser.state() == State::Full {
            self.last_full = Some((State::Full, self.parser.len(), self.parser.crc_ok()));
            if let Some(response) = parse_poll_response(self.parser.frame()) {
                self.response = Some(response);
                return Some(response);
            }
            self.parser.reset();
        }

        None
    }

    /// Returns the response found by [`feed`], if any.
    pub fn response(&self) -> Option<PollResponse> {
        self.response
    }

    /// Returns the diagnostics for the host response.
    pub fn diagnostics(&self) -> PollDiagnostics {
        let (state, len, crc_ok) = self.last_full.unwrap_or((
            self.parser.state(),
            self.parser.len(),
            self.parser.crc_ok(),
        ));

        let (idm, pmm) = match self.response {
            Some(response) => (response.idm, response.pmm),
            None => ([0u8; 8], [0u8; 8]),
        };

        PollDiagnostics {
            status: if self.response.is_some() { 0 } else { 1 },
            state,
            len,
            crc_ok,
            raw_len: self.raw_len,
            raw: self.raw,
            idm,
            pmm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_data::REAL_POLL_FRAME;
    use super::*;

    #[test]
    fn build_poll_matches_known_request() {
        assert_eq!(
            build_poll(0xffff),
            [0xb2, 0x4d, 0x06, 0x00, 0xff, 0xff, 0x00, 0x00, 0x09, 0x21]
        );
    }

    #[test]
    fn parses_real_response() {
        let response = parse_poll_response(&REAL_POLL_FRAME).unwrap();
        assert_eq!(
            response.idm,
            [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]
        );
        assert_eq!(
            response.pmm,
            [0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff]
        );
    }

    #[test]
    fn poll_session_parses_real_response() {
        let raw = super::super::test_data::real_poll_raw();
        let mut session = PollSession::new();
        let mut response = None;
        for &byte in raw.iter().chain([0u8].iter()) {
            response = response.or_else(|| session.feed(byte));
        }

        assert!(response.is_some());
        let diagnostics = session.diagnostics();
        assert_eq!(diagnostics.status, 0);
        assert_eq!(diagnostics.state, State::Full);
        assert_eq!(diagnostics.len, 22);
        assert!(diagnostics.crc_ok);
        assert_eq!(
            diagnostics.idm,
            [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]
        );
    }

    #[test]
    fn poll_session_recovers_from_false_length() {
        let raw = super::super::test_data::real_poll_raw();
        let mut session = PollSession::new();
        // Raw encoding of B2 4D 32: a false sync with length 0x32.
        let false_prefix = [0x4d, 0xb2, 0x4c, 0x00];
        let mut response = None;
        for &byte in false_prefix.iter().chain(raw.iter()).chain([0u8].iter()) {
            response = response.or_else(|| session.feed(byte));
        }

        assert!(response.is_some());
        let diagnostics = session.diagnostics();
        assert_eq!(diagnostics.len, 22);
        assert!(diagnostics.crc_ok);
    }

    #[test]
    fn poll_session_reports_crc_failure() {
        let mut frame = REAL_POLL_FRAME;
        frame[21] ^= 0xff;
        for byte in &mut frame {
            *byte = byte.reverse_bits();
        }

        let mut session = PollSession::new();
        for &byte in frame.iter().chain([0u8].iter()) {
            let _ = session.feed(byte);
        }

        let diagnostics = session.diagnostics();
        assert_eq!(diagnostics.status, 1);
        assert_eq!(diagnostics.state, State::Full);
        assert!(!diagnostics.crc_ok);
    }
}
