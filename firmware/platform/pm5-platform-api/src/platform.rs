//! The application-facing platform contract.

use crate::{
    Battery, Button, Bwm, Clock, FelicaTarget, Fpga, Iso18092, Leds, Power, ProfileFlash, Reboot,
    Usb,
};

/// Capabilities the application needs from the PM5 platform.
///
/// This is the boundary between application policy and the concrete platform
/// implementation. It contains only capability traits and the per-iteration
/// button service; it has no register access and no C types.
pub trait Platform:
    Usb
    + Bwm
    + Battery
    + Leds
    + Button
    + Clock
    + Reboot
    + Power
    + Fpga
    + Iso18092
    + FelicaTarget
    + ProfileFlash
{
    /// Services the power button once per main-loop iteration.
    fn poll(&mut self);
}
