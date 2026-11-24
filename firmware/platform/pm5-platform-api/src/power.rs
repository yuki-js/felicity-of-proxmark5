//! Reset and power control.

/// Reset into the PM5 bootrom.
pub trait Reboot {
    /// Requests the bootrom flash mode and resets. Does not return.
    fn reboot_to_bootloader(&mut self) -> !;
}

/// PM5 power control.
pub trait Power {
    /// Drives the power latch low and does not return.
    fn power_off(&mut self) -> !;
}
