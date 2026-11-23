#![no_std]
//! Hardware traits exposed by the system layer.
//!
//! The userland code talks to these traits; it does not see the AT32 SPL or
//! the C shim. FeliCa, USB streaming, and FPGA traits are added when those
//! services exist.

/// One of the four PM5 LEDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Led {
    /// LED A.
    A,
    /// LED B.
    B,
    /// LED C.
    C,
    /// LED D.
    D,
}

/// The four board LEDs.
///
/// The system uses LED A for the boot window and USB errors before the
/// application starts. After the application starts, the application owns all
/// four LEDs.
pub trait Leds {
    /// Turns one LED on or off.
    fn set(&mut self, led: Led, on: bool);

    /// Turns every LED off.
    fn all_off(&mut self) {
        for led in [Led::A, Led::B, Led::C, Led::D] {
            self.set(led, false);
        }
    }
}

/// Millisecond delay.
pub trait Clock {
    /// Busy-waits for at least `ms` milliseconds.
    fn delay_ms(&mut self, ms: u32);
}

/// USB CDC byte pipe.
pub trait Usb {
    /// Non-blocking read. Returns the number of bytes copied.
    fn read(&mut self, buf: &mut [u8]) -> usize;

    /// Writes a frame to the host. Returns false on failure.
    fn write(&mut self, data: &[u8]) -> bool;

    /// Returns true when the host has configured the CDC interface.
    fn connected(&mut self) -> bool;
}

/// Board button.
pub trait Button {
    /// Returns true while the button is pressed.
    fn pressed(&mut self) -> bool;
}

/// Reset into the PM5 bootrom.
pub trait Reboot {
    /// Requests the bootrom flash mode and resets. Does not return.
    fn reboot_to_bootloader(&mut self) -> !;
}
