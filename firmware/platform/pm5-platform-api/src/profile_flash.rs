//! Persistent profile storage in internal flash.

/// Read, erase, and write access to the profile storage region.
///
/// The implementation owns the flash region and bounds checks every access.
/// The region is erased in one operation; writes program already-erased flash.
pub trait ProfileFlash {
    /// Size of the profile storage region in bytes.
    fn profile_flash_size(&self) -> usize;

    /// Reads `buf.len()` bytes from `offset` in the profile storage region.
    /// Returns false when the range is outside the region.
    fn profile_flash_read(&self, offset: usize, buf: &mut [u8]) -> bool;

    /// Erases the profile storage region. Returns true on success.
    fn profile_flash_erase(&mut self) -> bool;

    /// Programs `data` at `offset` in an already-erased region.
    /// Returns false when the range is outside the region or programming fails.
    fn profile_flash_write(&mut self, offset: usize, data: &[u8]) -> bool;
}
