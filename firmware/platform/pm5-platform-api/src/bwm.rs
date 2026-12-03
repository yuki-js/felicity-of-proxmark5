//! BWM (BLE/WiFi) host transport.

/// A byte pipe to the BWM's forwarded host traffic.
///
/// The BWM wraps the host-protocol bytes in its own `app_com` framing. The
/// application sees only the host-protocol byte stream, exactly like USB.
pub trait Bwm {
    /// Reads host-protocol bytes forwarded by the ESP.
    fn bwm_read(&mut self, buf: &mut [u8]) -> usize;

    /// Wraps one host-protocol frame and sends it to the ESP.
    fn bwm_write(&mut self, data: &[u8]);

    /// Returns true when a BLE or WiFi client is connected.
    fn bwm_connected(&self) -> bool;

    /// Returns true when the ESP answered the UART probe at boot.
    fn bwm_available(&self) -> bool;

    /// Returns the negotiated UART baud, or 0 when the ESP is absent.
    fn bwm_baud(&self) -> u32;
}
