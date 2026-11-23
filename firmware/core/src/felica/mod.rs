//! FeliCa 212 kbps framing and polling.
//!
//! The parser follows the C reference in `reference/oldfirmware/src/fpga_ssc.c`,
//! which is derived from the Proxmark3 `armsrc/felica.c` parser. The FPGA
//! emits the demodulated stream LSB first; the sync word is `0xB24D`
//! (normal or inverted polarity).
//!
//! The parser only finds frames. [`PollSession`] adds the polling policy:
//! it rejects a false sync with an implausible length or command, and it
//! keeps listening after a CRC failure instead of returning at the first
//! bad frame.

mod crc;
mod frame;
mod poll;

pub use crc::{check_crc, crc16_xmodem};
pub use frame::{MAX_FRAME, Parser, Polarity, SYNC, State};
pub use poll::{
    POLL_COMMAND, POLL_REQUEST_LEN, POLL_RESPONSE, POLL_RESPONSE_LEN, PollDiagnostics,
    PollResponse, PollSession, RAW_SAMPLE_LEN, build_poll, parse_poll_response,
};

#[cfg(test)]
pub(crate) mod test_data {
    /// Polling response captured from the Tsukuba student card.
    pub const REAL_POLL_FRAME: [u8; 22] = [
        0xb2, 0x4d, 0x12, 0x01, 0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03, 0x03, 0x32, 0x42,
        0x82, 0x82, 0x47, 0xaa, 0xff, 0x02, 0x9b,
    ];

    /// The FPGA emits the demodulated stream with each byte's bit order
    /// reversed relative to the decoded frame.
    pub fn real_poll_raw() -> [u8; 22] {
        let mut raw = REAL_POLL_FRAME;
        for byte in &mut raw {
            *byte = byte.reverse_bits();
        }
        raw
    }
}
