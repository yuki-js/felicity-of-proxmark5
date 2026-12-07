#![no_std]
//! Host <-> felicity-pm5 protocol.
//!
//! The frame envelope is shared with the Go host. `GET_INFO` returns a
//! versioned TLV payload instead of JSON; the C reference's JSON is still
//! recognised by the host for the transition.

mod command;
mod dispatch;
mod frame;
mod info;
mod payload;

pub use command::Command;
pub use dispatch::{Dispatch, dispatch};
pub use frame::{
    CRC_SIZE, Decoder, Error, Frame, HEADER_SIZE, MAGIC0, MAGIC1, MAX_FRAME, MAX_PAYLOAD, VERSION,
    crc16_ccitt_false,
};
pub use info::{
    INFO_BUILD, INFO_COMMANDS, INFO_FORMAT_VERSION, INFO_NAME, INFO_PROTOCOLS, INFO_VERSION,
    encode_info,
};
pub use payload::{
    encode_felica_emulate, encode_felica_poll, encode_felica_read, encode_fpga_info,
    encode_fpga_ssc,
};

#[cfg(test)]
extern crate std;
