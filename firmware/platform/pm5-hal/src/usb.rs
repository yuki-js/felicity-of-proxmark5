//! USB CDC byte pipe.

/// USB CDC byte pipe.
pub trait Usb {
    /// Non-blocking read. Returns the number of bytes copied.
    fn read(&mut self, buf: &mut [u8]) -> usize;

    /// Writes a frame to the host. Returns false on failure.
    fn write(&mut self, data: &[u8]) -> bool;

    /// Returns true when the host has configured the CDC interface.
    fn connected(&mut self) -> bool;
}
