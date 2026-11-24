#![no_std]
//! PM5 FPGA bitstream load, Gowin JTAG, and generic HF transport.
//!
//! The bitstream is embedded in the application image. The Gowin JTAG
//! bit-banger stays vendor C. The SSC command and capture registers, the HF
//! field policy, and the protocol framing are Rust. The Rust code reaches the
//! SPI, DMA, and TMR registers with volatile MMIO at the offsets that
//! `shim/fpga_ssc.c` checks against the vendor headers at compile time.
//!
//! `bitstream` loads the bitstream, `board` maps the FPGA pins and the two
//! SPI ports, `transport` is the HF reader path, `target` is ISO18092 target
//! mode, and `diagnostics` runs the SSC capture test. `vendor` holds the AT32
//! register values they all use.

mod bitstream;
mod board;
mod diagnostics;
mod target;
mod transport;
mod vendor;

pub use bitstream::{BITSTREAM, fpga_load, info, load};
pub use diagnostics::ssc_test;
pub use target::{target_clock, target_read, target_send_at, target_start, target_stop};
pub use transport::{hf_field_off, hf_field_on, hf_init, hf_set_pwm, hf_transceive};
