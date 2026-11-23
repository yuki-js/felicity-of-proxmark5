#![no_std]
#![forbid(unsafe_code)]
//! PM5 protocol and RF logic.
//!
//! This crate has no hardware dependencies. The firmware implements the
//! traits in [`rf`] and drives the codecs here from the BSP.
//!
//! The layers are deliberately separate. The RF transport is shared, but
//! FeliCa, ISO14443A, and ISO14443B keep their own frame parsers, command
//! sets, and error types. There is no generic NFC frame or protocol trait.
//! The protocol is selected by the host command, not guessed from the air.

pub mod felica;
pub mod iso14443a;
pub mod iso14443b;
pub mod iso7816;
pub mod protocol;
pub mod rf;

#[cfg(test)]
extern crate std;
