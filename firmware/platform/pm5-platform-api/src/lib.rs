#![no_std]
//! Application-facing platform API.
//!
//! The application talks to these capability traits; it does not see the AT32
//! SPL, the vendor C, or the concrete `pm5-system` types. `pm5-system`
//! implements [`Platform`] and the individual capability traits.

mod button;
mod clock;
mod fpga;
mod iso18092;
mod led;
mod platform;
mod power;
mod usb;

pub use button::Button;
pub use clock::Clock;
pub use fpga::{Fpga, FpgaInfo, SscCapture};
pub use iso18092::{FelicaTarget, Iso18092};
pub use led::{Led, Leds};
pub use platform::Platform;
pub use power::{Power, Reboot};
pub use usb::Usb;
