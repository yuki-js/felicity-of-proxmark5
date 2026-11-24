//! Board LED types and control.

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
