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

pub use command::Command;
pub use dispatch::{dispatch, Dispatch};
pub use frame::{
    crc16_ccitt_false, Decoder, Error, Frame, CRC_SIZE, HEADER_SIZE, MAGIC0, MAGIC1, MAX_FRAME,
    MAX_PAYLOAD, VERSION,
};
pub use info::{encode_info, INFO_BUILD, INFO_COMMANDS, INFO_FORMAT_VERSION, INFO_NAME, INFO_VERSION};

#[cfg(test)]
extern crate std;
