#![no_std]
#![forbid(unsafe_code)]
//! PM5 protocol and RF logic.
//!
//! This crate has no hardware dependencies. The firmware implements the
//! traits in [`rf`] and drives the codecs here from the BSP.
//!
//! The layers are deliberately separate. The RF transport is shared, but
//! FeliCa keeps its own frame parser, command set, and error type. ISO14443A
//! and ISO14443B will be added as separate modules after the FeliCa path
//! reaches parity with the C reference.

pub mod felica;
pub mod protocol;
pub mod rf;

#[cfg(test)]
extern crate std;
