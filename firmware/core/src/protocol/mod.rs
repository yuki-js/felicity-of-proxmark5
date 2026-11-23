//! Host <-> PM5 wire protocol.
//!
//! Frame layout (little endian):
//!
//! ```text
//! 0  2  magic 0xA5 0x5A
//! 2  1  version
//! 3  1  command
//! 4  1  sequence
//! 5  2  payload length
//! 7  N  payload
//! 7+N 2  CRC-16/CCITT-FALSE over the header and payload
//! ```
//!
//! The high bit of the command marks a response. Payload layouts stay
//! protocol-specific; only the envelope is shared.

mod command;
mod dispatch;
mod frame;
mod payload;

pub use command::Command;
pub use dispatch::{Dispatch, GET_INFO, Handlers, dispatch};
pub use frame::{
    CRC_SIZE, Decoder, Error, Frame, HEADER_SIZE, MAGIC0, MAGIC1, MAX_FRAME, MAX_PAYLOAD, VERSION,
    crc16_ccitt_false,
};
pub use payload::{
    FpgaInfo, SscSample, encode_fpga_info, encode_poll_diagnostics, encode_ssc_sample,
    poll_system_code,
};
