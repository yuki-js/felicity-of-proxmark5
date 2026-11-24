#![no_std]
//! Hardware traits exposed by the system layer.
//!
//! The userland code talks to these traits; it does not see the AT32 SPL or
//! the C shims. The modules group the traits by board responsibility.

mod button;
mod clock;
mod fpga;
mod iso18092;
mod led;
mod power;
mod usb;

pub use button::Button;
pub use clock::Clock;
pub use fpga::{Fpga, FpgaInfo, SscCapture};
pub use iso18092::{FelicaTarget, Iso18092};
pub use led::{Led, Leds};
pub use power::{Power, Reboot};
pub use usb::Usb;
