//! Millisecond timing.

/// Millisecond delay.
pub trait Clock {
    /// Busy-waits for at least `ms` milliseconds.
    fn delay_ms(&mut self, ms: u32);
}
