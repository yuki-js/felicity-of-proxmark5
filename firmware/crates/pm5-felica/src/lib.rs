#![no_std]
#![forbid(unsafe_code)]
//! FeliCa polling frame parser, target responses, and diagnostics.
//!
//! The FPGA SSC delivers demodulated bytes with the bit order reversed. The
//! sync (`0xB24D`), the length byte, and the CRC are found at a bit offset
//! inside that stream, in either polarity. This parser follows the state
//! machine from the C reference and keeps the same diagnostics.
//!
//! The target side builds answers for Polling, Request Service, Request
//! Response, and Read Without Encryption from a fixed card profile.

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
/// Request Service command (U-MAN 4.4.3).
pub const CMD_REQUEST_SERVICE: u8 = 0x02;
/// Request Service response (U-MAN 4.4.3).
pub const RES_REQUEST_SERVICE: u8 = 0x03;
/// Request Response command (U-MAN 4.4.4).
pub const CMD_REQUEST_RESPONSE: u8 = 0x04;
/// Request Response response (U-MAN 4.4.4).
pub const RES_REQUEST_RESPONSE: u8 = 0x05;
/// Read Without Encryption command (U-MAN 4.4.5).
pub const CMD_READ_WITHOUT_ENCRYPTION: u8 = 0x06;
/// Read Without Encryption response (U-MAN 4.4.5).
pub const RES_READ_WITHOUT_ENCRYPTION: u8 = 0x07;
/// A FeliCa polling response is 22 bytes: sync 2, length 1, data 17, CRC 2.
pub const POLL_RESPONSE_LEN: usize = 22;
/// A polling frame is sync 2, length 1, command 1, data 4, CRC 2.
pub const POLL_FRAME_LEN: usize = 10;
/// The reader sends six preamble bytes, the polling frame, and two trailing
/// zero bytes.
pub const POLL_REQUEST_LEN: usize = 18;
/// Number of raw SSC bytes kept for diagnostics.
pub const RAW_DIAG_LEN: usize = 16;

/// Fixed target card profile: IDm.
///
/// The emulator answers Polling with this IDm and the other target commands
/// only when their IDm field matches. The value is the one used by the
/// `rcs380 emulate` diagnostic.
pub const TARGET_IDM: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
/// Fixed target card profile: PMm.
///
/// PMm is the IC Code `0x0001` followed by six maximum-response-time bytes.
/// `0xff` sets the largest A, B, and E values in U-MAN 2.3.4, so every
/// non-Polling command has a generous response-time bound.
pub const TARGET_PMM: [u8; 8] = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
/// System code of the fixed target card profile.
///
/// The Polling path still answers any requested system code, as it did before
/// this profile existed. This constant documents the System 0 code that the
/// profile describes.
pub const TARGET_SYSTEM_CODE: u16 = 0x0003;
/// Service code for a Random Service with Read Only Access and no
/// authentication (U-MAN Table 3-2, Service Attribute `001011b`).
pub const TARGET_SERVICE_READ_ONLY: u16 = 0x000b;
/// Service code for a Random Service with Read/Write Access and no
/// authentication (U-MAN Table 3-2, Service Attribute `001001b`).
pub const TARGET_SERVICE_READ_WRITE: u16 = 0x0009;
/// Block size of the fixed target card profile.
pub const TARGET_BLOCK_SIZE: usize = 16;
/// Number of Blocks assigned to [`TARGET_SERVICE_READ_ONLY`].
pub const TARGET_READ_ONLY_BLOCK_COUNT: usize = 2;
/// Number of Blocks assigned to [`TARGET_SERVICE_READ_WRITE`].
pub const TARGET_READ_WRITE_BLOCK_COUNT: usize = 4;
/// Deterministic Block Data for [`TARGET_SERVICE_READ_ONLY`].
///
/// Block `n` is filled with `0x10 * n + i` for byte `i`, so the two Blocks
/// read as `00 01 ... 0f` and `10 11 ... 1f`.
pub const TARGET_READ_ONLY_BLOCKS: [[u8; TARGET_BLOCK_SIZE]; TARGET_READ_ONLY_BLOCK_COUNT] = [
    [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f,
    ],
    [
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e,
        0x1f,
    ],
];
/// Deterministic Block Data for [`TARGET_SERVICE_READ_WRITE`].
///
/// Block `n` is filled with `0xa0 + 0x10 * n + i` for byte `i`, so the four
/// Blocks read as `a0 ... af`, `b0 ... bf`, `c0 ... cf`, and `d0 ... df`.
/// The emulator does not implement writes; the Read/Write attribute only
/// describes the profile.
pub const TARGET_READ_WRITE_BLOCKS: [[u8; TARGET_BLOCK_SIZE]; TARGET_READ_WRITE_BLOCK_COUNT] = [
    [
        0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae,
        0xaf,
    ],
    [
        0xb0, 0xb1, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xbb, 0xbc, 0xbd, 0xbe,
        0xbf,
    ],
    [
        0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce,
        0xcf,
    ],
    [
        0xd0, 0xd1, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xdb, 0xdc, 0xdd, 0xde,
        0xdf,
    ],
];
/// Current Mode reported by Request Response. The emulator stays in Mode0.
pub const TARGET_MODE: u8 = 0x00;
/// Key Version reported for an existing Node. U-MAN 4.4.3 only requires a
/// version value; the profile has no keys, so any non-`ffff` value works.
pub const TARGET_NODE_KEY_VERSION: u16 = 0x0001;
/// Key Version that means "the specified Node does not exist" (U-MAN 4.4.3).
pub const TARGET_NO_KEY_VERSION: u16 = 0xffff;

/// Status Flag1 for successful completion (U-MAN 4.5.1).
pub const STATUS_FLAG1_OK: u8 = 0x00;
/// Status Flag1 for an error that is not tied to a list element (U-MAN 4.5.1).
pub const STATUS_FLAG1_GENERAL: u8 = 0xff;
/// Status Flag2 for successful completion (U-MAN Table 4-11).
pub const STATUS_FLAG2_OK: u8 = 0x00;
/// Status Flag2 `a1h`: Number of Service or Number of Node is out of range.
pub const STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE: u8 = 0xa1;
/// Status Flag2 `a2h`: Number of Block is out of range.
pub const STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK: u8 = 0xa2;
/// Status Flag2 `a3h`: a Block List Service Code List Order is out of range.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_ORDER: u8 = 0xa3;
/// Status Flag2 `a6h`: a Node in the Service Code List does not exist.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_CODE: u8 = 0xa6;
/// Status Flag2 `a7h`: a Block List Access Mode is not `000b`.
pub const STATUS_FLAG2_ILLEGAL_ACCESS_MODE: u8 = 0xa7;
/// Status Flag2 `a8h`: a Block Number exceeds the Blocks assigned to the
/// Service.
pub const STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER: u8 = 0xa8;

/// Maximum Number of Service in a Read Without Encryption request
/// (U-MAN 4.4.5).
pub const MAX_READ_SERVICES: usize = 16;
/// Maximum Number of Block this target returns in one Read Without
/// Encryption response. Eight 16-byte Blocks keep the whole target frame
/// inside [`MAX_FRAME`].
pub const MAX_READ_BLOCKS: usize = 8;
/// Preamble bytes before a target response frame.
pub const TARGET_PREAMBLE: usize = 6;
/// Trailing zero bytes after a target response frame.
pub const TARGET_TRAILER: usize = 2;
/// Frame bytes with no response data: sync 2, length 1, response code 1,
/// IDm 8, and CRC 2.
pub const TARGET_FRAME_OVERHEAD: usize = 14;
/// Maximum response data that fits in one target frame.
pub const TARGET_MAX_DATA: usize =
    MAX_FRAME - TARGET_PREAMBLE - TARGET_TRAILER - TARGET_FRAME_OVERHEAD;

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

/// Returns the command-and-data part of a request frame.
///
/// A request frame is sync, length, command-and-data, and CRC. The length byte
/// is the command-and-data length plus one, so the total is `length + 4`.
fn request_payload(frame: &[u8], command: u8) -> Option<&[u8]> {
    if frame.len() < 6 || frame[0] != 0xb2 || frame[1] != 0x4d || frame[3] != command {
        return None;
    }
    let length = frame[2] as usize;
    if length + 4 != frame.len() {
        return None;
    }
    Some(&frame[3..frame.len() - 2])
}

/// Returns true when the addressed IDm belongs to the fixed target profile.
fn request_idm_matches(payload: &[u8]) -> bool {
    payload.len() >= 9 && payload[1..9] == TARGET_IDM
}

/// Builds the response to a Request Service command (U-MAN 4.4.3).
///
/// Command packet: code `02h`, IDm (8 bytes), Number of Node (1), Node Code
/// List (2n, little endian). Response packet: code `03h`, IDm (8), Number of
/// Node (1), Node Key Version List (2n, little endian).
///
/// The response returns one key version per requested Node, in request order.
/// Existing services report [`TARGET_NODE_KEY_VERSION`]; unknown services
/// report `ffffh` (the manual's "Node does not exist" marker). The system code
/// `ffffh` asks for the System key version, which the profile also reports as
/// [`TARGET_NODE_KEY_VERSION`].
///
/// Returns `None` for a frame whose length, IDm, or Number of Node is invalid;
/// U-MAN 4.4.3 requires no response in those cases.
pub fn request_service_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SERVICE)?;
    if payload.len() < 10 || !request_idm_matches(payload) {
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
        let key_version = match node_code {
            TARGET_SERVICE_READ_ONLY | TARGET_SERVICE_READ_WRITE => TARGET_NODE_KEY_VERSION,
            TARGET_NO_KEY_VERSION => TARGET_NODE_KEY_VERSION,
            _ => TARGET_NO_KEY_VERSION,
        };
        data[1 + 2 * index..3 + 2 * index].copy_from_slice(&key_version.to_le_bytes());
    }

    target_frame(
        &TARGET_IDM,
        RES_REQUEST_SERVICE,
        &data[..1 + 2 * node_count],
    )
}

/// Builds the response to a Request Response command (U-MAN 4.4.4).
///
/// Command packet: code `04h`, IDm (8 bytes). Response packet: code `05h`,
/// IDm (8), Mode (1). The profile keeps Mode at [`TARGET_MODE`] (Mode0).
pub fn request_response_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_RESPONSE)?;
    if payload.len() != 9 || !request_idm_matches(payload) {
        return None;
    }

    target_frame(&TARGET_IDM, RES_REQUEST_RESPONSE, &[TARGET_MODE])
}

/// Returns the Block Data table for a service code in the profile.
fn target_blocks(service_code: u16) -> Option<&'static [[u8; TARGET_BLOCK_SIZE]]> {
    match service_code {
        TARGET_SERVICE_READ_ONLY => Some(&TARGET_READ_ONLY_BLOCKS),
        TARGET_SERVICE_READ_WRITE => Some(&TARGET_READ_WRITE_BLOCKS),
        _ => None,
    }
}

/// Builds a Read Without Encryption error response.
///
/// Status Flag1 locates the failing Block List or Service Code List element
/// (1-based), or is `ffh` when the error is not tied to a list element.
/// Status Flag2 is the detail from U-MAN Table 4-12.
fn read_error(status_flag1: u8, status_flag2: u8) -> Option<([u8; MAX_FRAME], usize)> {
    target_frame(
        &TARGET_IDM,
        RES_READ_WITHOUT_ENCRYPTION,
        &[status_flag1, status_flag2],
    )
}

/// Builds the response to a Read Without Encryption command (U-MAN 4.4.5).
///
/// Command packet: code `06h`, IDm (8 bytes), Number of Service (1), Service
/// Code List (2m, little endian), Number of Block (1), Block List (2n to 3n
/// bytes). Response packet: code `07h`, IDm (8), Status Flag1 (1), Status
/// Flag2 (1), and on success Number of Block (1) followed by 16n Block Data
/// bytes.
///
/// A successful response is Status Flag1 `00h`, Status Flag2 `00h`, Number of
/// Block, and the 16-byte Block Data in request order. An unknown service, an
/// unknown block, an out-of-range list order, or a non-zero Access Mode returns
/// the corresponding Status Flag pair from U-MAN 4.5 instead of Block Data.
pub fn read_without_encryption_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_READ_WITHOUT_ENCRYPTION)?;
    if payload.len() < 11 || !request_idm_matches(payload) {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return read_error(STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE);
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
        if target_blocks(service).is_none() {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_CODE);
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return read_error(STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
    }

    let mut blocks = [(0usize, 0u16); MAX_READ_BLOCKS];
    let mut cursor = service_end + 1;
    for (index, block) in blocks.iter_mut().take(block_count).enumerate() {
        let &d0 = payload.get(cursor)?;
        let access_mode = (d0 >> 4) & 0x07;
        let service_order = (d0 & 0x0f) as usize;
        if access_mode != 0 {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
        }
        if service_order >= service_count {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER);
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

    let mut data = [0u8; 3 + TARGET_BLOCK_SIZE * MAX_READ_BLOCKS];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = block_count as u8;
    for (index, &(service_order, block_number)) in blocks[..block_count].iter().enumerate() {
        let Some(service_blocks) = target_blocks(services[service_order]) else {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_CODE);
        };
        let Some(block) = service_blocks.get(block_number as usize) else {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER);
        };
        let offset = 3 + TARGET_BLOCK_SIZE * index;
        data[offset..offset + TARGET_BLOCK_SIZE].copy_from_slice(block);
    }

    target_frame(
        &TARGET_IDM,
        RES_READ_WITHOUT_ENCRYPTION,
        &data[..3 + TARGET_BLOCK_SIZE * block_count],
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

    /// Builds one request frame around `data` (the bytes after the command).
    fn target_request(command: u8, data: &[u8]) -> std::vec::Vec<u8> {
        let length = 2 + data.len();
        let mut frame = std::vec![0xb2, 0x4d, length as u8, command];
        frame.extend_from_slice(data);
        let crc = crc16_xmodem(&frame[2..]);
        frame.extend_from_slice(&crc.to_be_bytes());
        frame
    }

    fn target_data(extra: &[u8]) -> std::vec::Vec<u8> {
        let mut data = TARGET_IDM.to_vec();
        data.extend_from_slice(extra);
        data
    }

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

    #[test]
    fn target_frame_rejects_data_that_does_not_fit() {
        let max = [0u8; TARGET_MAX_DATA];
        assert!(target_frame(&TARGET_IDM, RES_READ_WITHOUT_ENCRYPTION, &max).is_some());

        let over = [0u8; TARGET_MAX_DATA + 1];
        assert!(target_frame(&TARGET_IDM, RES_READ_WITHOUT_ENCRYPTION, &over).is_none());
    }

    #[test]
    fn request_service_reports_the_profile_services() {
        let mut extra = std::vec![2];
        extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));

        let (tx, len) = request_service_response(&request).expect("request service response");

        assert_eq!(len, TARGET_PREAMBLE + 19 + TARGET_TRAILER);
        assert_eq!(&tx[..TARGET_PREAMBLE], &[0; TARGET_PREAMBLE]);
        assert_eq!(&tx[TARGET_PREAMBLE..TARGET_PREAMBLE + 2], &[0xb2, 0x4d]);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0f);
        assert_eq!(tx[TARGET_PREAMBLE + 3], RES_REQUEST_SERVICE);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], 2);
        assert_eq!(&tx[19..23], &[0x01, 0x00, 0x01, 0x00]);
        assert_eq!(crc16_xmodem(&tx[8..8 + 17]), 0);
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn request_service_marks_unknown_nodes_and_finds_the_system() {
        let mut extra = std::vec![3];
        extra.extend_from_slice(&0x1234u16.to_le_bytes());
        extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        extra.extend_from_slice(&TARGET_NO_KEY_VERSION.to_le_bytes());
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));

        let (tx, len) = request_service_response(&request).expect("request service response");

        assert_eq!(len, TARGET_PREAMBLE + 21 + TARGET_TRAILER);
        assert_eq!(tx[18], 3);
        assert_eq!(&tx[19..21], &[0xff, 0xff]);
        assert_eq!(&tx[21..23], &[0x01, 0x00]);
        assert_eq!(&tx[23..25], &[0x01, 0x00]);
        assert_eq!(crc16_xmodem(&tx[8..8 + 19]), 0);
    }

    #[test]
    fn request_service_rejects_bad_counts_and_idms() {
        let mut empty = TARGET_IDM.to_vec();
        empty.push(0);
        assert!(request_service_response(&target_request(CMD_REQUEST_SERVICE, &empty)).is_none());

        let mut too_many = TARGET_IDM.to_vec();
        too_many.push(33);
        too_many.extend_from_slice(&[0; 66]);
        assert!(
            request_service_response(&target_request(CMD_REQUEST_SERVICE, &too_many)).is_none()
        );

        let mut foreign = [0u8; 8];
        foreign.copy_from_slice(&TARGET_IDM);
        foreign[0] ^= 0x01;
        let mut data = foreign.to_vec();
        data.push(1);
        data.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        assert!(request_service_response(&target_request(CMD_REQUEST_SERVICE, &data)).is_none());

        let mut truncated = target_request(CMD_REQUEST_SERVICE, &target_data(&[1, 0x0b, 0x00]));
        truncated.pop();
        assert!(request_service_response(&truncated).is_none());
    }

    #[test]
    fn request_response_reports_mode_zero() {
        let request = target_request(CMD_REQUEST_RESPONSE, &TARGET_IDM);

        let (tx, len) = request_response_response(&request).expect("request response response");

        assert_eq!(len, TARGET_PREAMBLE + 15 + TARGET_TRAILER);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0b);
        assert_eq!(tx[TARGET_PREAMBLE + 3], RES_REQUEST_RESPONSE);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], TARGET_MODE);
        assert_eq!(crc16_xmodem(&tx[8..8 + 13]), 0);
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn request_response_rejects_foreign_idm() {
        let mut idm = TARGET_IDM;
        idm[7] ^= 0xff;
        let request = target_request(CMD_REQUEST_RESPONSE, &idm);
        assert!(request_response_response(&request).is_none());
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
            read_without_encryption_response(&request).expect("read without encryption response");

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
            read_without_encryption_response(&request).expect("read without encryption response");

        assert_eq!(len, TARGET_PREAMBLE + 49 + TARGET_TRAILER);
        assert_eq!(tx[18], STATUS_FLAG1_OK);
        assert_eq!(tx[19], STATUS_FLAG2_OK);
        assert_eq!(tx[20], 2);
        assert_eq!(&tx[21..37], &TARGET_READ_ONLY_BLOCKS[1]);
        assert_eq!(&tx[37..53], &TARGET_READ_ONLY_BLOCKS[0]);
        assert_eq!(crc16_xmodem(&tx[8..8 + 47]), 0);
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
            read_without_encryption_response(&request).expect("read without encryption response");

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
        extra.extend_from_slice(&0x1234u16.to_le_bytes());
        extra.push(1);
        extra.extend_from_slice(&[0x80, 0x00]);
        let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &extra);

        let (tx, _) =
            read_without_encryption_response(&request).expect("read without encryption response");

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
            read_without_encryption_response(&request).expect("read without encryption response");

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
            read_without_encryption_response(&request).expect("read without encryption response");
        assert_eq!(tx[18], STATUS_FLAG1_GENERAL);
        assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE);

        let mut too_many_blocks = TARGET_IDM.to_vec();
        too_many_blocks.push(1);
        too_many_blocks.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
        too_many_blocks.push(9);
        let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &too_many_blocks);
        let (tx, _) =
            read_without_encryption_response(&request).expect("read without encryption response");
        assert_eq!(tx[18], STATUS_FLAG1_GENERAL);
        assert_eq!(tx[19], STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);

        let mut bad_service_order = TARGET_IDM.to_vec();
        bad_service_order.push(1);
        bad_service_order.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
        bad_service_order.push(1);
        bad_service_order.extend_from_slice(&[0x81, 0x00]);
        let request = target_request(CMD_READ_WITHOUT_ENCRYPTION, &bad_service_order);
        let (tx, _) =
            read_without_encryption_response(&request).expect("read without encryption response");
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

        assert!(read_without_encryption_response(&request).is_none());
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

        assert!(read_without_encryption_response(&request).is_none());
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
