#![no_std]
//! Raw C ABI for the AT32 SPL and the thin SPL glue.
//!
//! This crate contains vendor SPL functions and small wrappers for SPL
//! macros, static inline helpers, and bitfields, with one module per
//! peripheral. Board sequencing, clock policy, and protocol logic live in
//! Rust.

mod crm;
mod dma;
mod flash;
mod gpio;
mod spi;
mod system;
mod tmr;
mod usart;

pub use crm::*;
pub use dma::*;
pub use flash::*;
pub use gpio::*;
pub use spi::*;
pub use system::*;
pub use tmr::*;
pub use usart::*;
