#![no_std]
#![forbid(unsafe_code)]
//! FeliCa polling frame parser and diagnostics.
//!
//! The FPGA SSC delivers demodulated bytes with the bit order reversed. The
//! sync (`0xB24D`), the length byte, and the CRC are found at a bit offset
//! inside that stream, in either polarity. This parser follows the state
//! machine from the C reference and keeps the same diagnostics.

#[cfg(test)]
extern crate std;

/// Maximum RF frame size, including sync, length, data, and CRC.
pub const MAX_FRAME: usize = 260;
/// FeliCa sync pattern.
pub const SYNC: u16 = 0xb24d;
/// Polling request command.
pub const CMD_POLLING: u8 = 0x00;
/// Polling response command.
pub const RES_POLLING: u8 = 0x01;
/// A FeliCa polling response is 22 bytes: sync 2, length 1, data 17, CRC 2.
pub const POLL_RESPONSE_LEN: usize = 22;
/// A polling frame is sync 2, length 1, command 1, data 4, CRC 2.
pub const POLL_FRAME_LEN: usize = 10;
/// The reader sends six preamble bytes, the polling frame, and two trailing
/// zero bytes.
pub const POLL_REQUEST_LEN: usize = 18;
/// Number of raw SSC bytes kept for diagnostics.
pub const RAW_DIAG_LEN: usize = 16;

/// Parser state. The numeric values are part of the host diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    /// Waiting for a non-zero sample.
    Unsynced = 0,
    /// Looking for the 16-bit sync.
    TryingSync = 1,
    /// Reading the length byte.
    GetLength = 2,
    /// Reading the command and data bytes.
    GetData = 3,
    /// Reading the two CRC bytes.
    GetCrc = 4,
    /// A complete frame is in the buffer.
    Full = 5,
}

impl State {
    /// Returns the numeric state used by the host diagnostics.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Polarity {
    Unknown,
    Normal,
    Inverted,
}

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

/// CRC-16/XMODEM: polynomial 0x1021, initial value 0, no reflection.
pub fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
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

/// Maximum polling response frame with optional request data: sync 2,
/// length 1, response 1, IDm 8, PMm 8, optional 2, CRC 2.
pub const POLL_RESPONSE_MAX_FRAME: usize = 24;
/// Six preamble bytes, the response frame, and two trailing zero bytes.
pub const POLL_RESPONSE_MAX: usize = 32;
/// Preamble length for a polling response.
pub const POLL_RESPONSE_PREAMBLE: usize = 6;
/// Trailing zero bytes that let the FPGA finish the last frame byte.
pub const POLL_RESPONSE_TRAILER: usize = 2;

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
        0x02 => &[0x00, 0x01],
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

/// Streaming FeliCa frame parser.
pub struct FelicaParser {
    state: State,
    shift_reg: u16,
    shift_reg_inv: u16,
    pos_cnt: usize,
    crc_ok: bool,
    rem_len: i32,
    len: u16,
    byte_offset: u8,
    polarity: Polarity,
    frame: [u8; MAX_FRAME],
}

impl Default for FelicaParser {
    fn default() -> Self {
        Self::new()
    }
}

impl FelicaParser {
    /// Creates a parser in the unsynchronised state.
    pub const fn new() -> Self {
        Self {
            state: State::Unsynced,
            shift_reg: 0,
            shift_reg_inv: 0,
            pos_cnt: 0,
            crc_ok: false,
            rem_len: 0,
            len: 0,
            byte_offset: 0,
            polarity: Polarity::Unknown,
            frame: [0; MAX_FRAME],
        }
    }

    /// Resets the parser to the unsynchronised state.
    pub fn reset(&mut self) {
        self.state = State::Unsynced;
        self.shift_reg = 0;
        self.shift_reg_inv = 0;
        self.pos_cnt = 0;
        self.crc_ok = false;
        self.rem_len = 0;
        self.len = 0;
        self.byte_offset = 0;
        self.polarity = Polarity::Unknown;
    }

    /// Current parser state.
    pub const fn state(&self) -> State {
        self.state
    }

    /// Frame length from the length byte plus 4, or 0.
    pub const fn len(&self) -> u16 {
        self.len
    }

    /// True when the CRC of the last complete frame checked out.
    pub const fn crc_ok(&self) -> bool {
        self.crc_ok
    }

    /// Number of frame bytes written so far.
    pub const fn pos_cnt(&self) -> usize {
        self.pos_cnt
    }

    /// The frame buffer. Only the first [`Self::pos_cnt`] bytes are meaningful.
    pub fn frame(&self) -> &[u8] {
        &self.frame
    }

    /// Feeds one raw SSC byte.
    pub fn feed(&mut self, mut value: u8) {
        match self.state {
            State::Unsynced => {
                if value > 0 {
                    let reflected = value.reverse_bits();
                    self.shift_reg = reflected as u16;
                    self.shift_reg_inv = !reflected as u16;
                    self.polarity = Polarity::Unknown;
                    self.state = State::TryingSync;
                }
            }
            State::TryingSync => {
                let mut normal = value;
                let mut inverted = !value;

                for i in 0..8 {
                    let sync_normal = self.shift_reg == SYNC;
                    let sync_inverted = self.shift_reg_inv == SYNC;

                    if sync_normal || sync_inverted {
                        let mut shifted = if sync_inverted { inverted } else { normal };
                        self.state = State::GetLength;
                        self.frame[0] = 0xb2;
                        self.frame[1] = 0x4d;
                        self.frame[2] = 0;
                        self.byte_offset = i;
                        self.polarity = if sync_inverted {
                            Polarity::Inverted
                        } else {
                            Polarity::Normal
                        };
                        for _ in i..8 {
                            self.frame[2] = (self.frame[2] << 1) + (shifted & 1);
                            shifted >>= 1;
                        }
                        self.pos_cnt = 2;
                        return;
                    }

                    self.shift_reg = (self.shift_reg << 1) + (normal & 1) as u16;
                    self.shift_reg_inv = (self.shift_reg_inv << 1) + (inverted & 1) as u16;
                    normal >>= 1;
                    inverted >>= 1;
                }
            }
            State::GetLength => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                let length = self.frame[2];
                if length == 0 || length as usize + 4 > MAX_FRAME {
                    self.reset();
                    return;
                }
                self.rem_len = length as i32 - 1;
                self.len = length as u16 + 4;
                self.state = State::GetData;
            }
            State::GetData => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.state = State::GetCrc;
                    self.rem_len = 2;
                }
            }
            State::GetCrc => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.rem_len = 0;
                    self.crc_ok =
                        self.len >= 5 && crc16_xmodem(&self.frame[2..self.len as usize]) == 0;
                    self.state = State::Full;
                }
            }
            State::Full => {}
        }
    }

    fn apply_polarity(&self, value: u8) -> u8 {
        if self.polarity == Polarity::Inverted {
            !value
        } else {
            value
        }
    }

    fn shift_in_byte(&mut self, mut value: u8) {
        for _ in 0..self.byte_offset {
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) + (value & 1);
            value >>= 1;
        }
        self.pos_cnt += 1;
        self.rem_len -= 1;
        for _ in self.byte_offset..8 {
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) + (value & 1);
            value >>= 1;
        }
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

    const GOLDEN: [u8; 22] = [
        0xb2, 0x4d, 0x12, 0x01, 0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03, 0x03, 0x32, 0x42,
        0x82, 0x82, 0x47, 0xaa, 0xff, 0x02, 0x9b,
    ];

    fn reversed(value: u8) -> u8 {
        value.reverse_bits()
    }

    fn raw_stream(frame: &[u8]) -> std::vec::Vec<u8> {
        let mut out: std::vec::Vec<u8> = frame.iter().map(|&b| reversed(b)).collect();
        out.push(0);
        out
    }

    #[test]
    fn crc_covers_length_data_and_crc() {
        assert_eq!(crc16_xmodem(&GOLDEN[2..]), 0);
    }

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

    /// Prepends `shift` zero bits to the LSB-first raw stream and repacks it
    /// into bytes. This moves the sync away from a byte boundary.
    fn shift_bits(raw: &[u8], shift: usize) -> std::vec::Vec<u8> {
        let mut bits: std::vec::Vec<u8> = std::vec::Vec::new();
        for _ in 0..shift {
            bits.push(0);
        }
        for &byte in raw {
            for bit in 0..8 {
                bits.push((byte >> bit) & 1);
            }
        }
        let mut out: std::vec::Vec<u8> = std::vec::Vec::new();
        for chunk in bits.chunks(8) {
            let mut byte = 0u8;
            for (index, &bit) in chunk.iter().enumerate() {
                byte |= bit << index;
            }
            out.push(byte);
        }
        out.push(0);
        out
    }
}
