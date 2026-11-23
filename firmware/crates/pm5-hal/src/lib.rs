#![no_std]
//! Hardware traits exposed by the system layer.
//!
//! The userland code talks to these traits; it does not see the AT32 SPL or
//! the C shim. FeliCa, USB streaming, and FPGA traits are added when those
//! services exist.

/// A single LED.
pub trait Led {
    /// Turns the LED on or off.
    fn set(&mut self, on: bool);
}

/// Millisecond delay.
pub trait Clock {
    /// Busy-waits for at least `ms` milliseconds.
    fn delay_ms(&mut self, ms: u32);
}

/// Reset into the PM5 bootrom.
pub trait Reboot {
    /// Requests the bootrom flash mode and resets. Does not return.
    fn reboot_to_bootloader(&mut self) -> !;
}
