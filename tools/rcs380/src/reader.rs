//! Port-100 opening and the PM5 FeliCa target profile values shared by the
//! commands.

use felica::driver::errors::DriverError;
use felica::driver::port100::Device;
use felica::{LocalTarget, RemoteTarget, UnsupportedTargetError, UsbTransport, open_port100};

/// Fixed profile IDm used by the PM5 FeliCa target emulator.
pub(crate) const TARGET_IDM: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
/// Fixed profile PMm used by the PM5 FeliCa target emulator.
pub(crate) const TARGET_PMM: [u8; 8] = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
/// System code of the fixed target card profile.
pub(crate) const TARGET_SYSTEM_CODE: u16 = 0x0123;

/// The concrete Port-100 device returned by [`open_device`].
pub(crate) type Port100 = Device<UsbTransport>;

/// Opens the attached Port-100 (RC-S380) reader.
pub(crate) fn open_device() -> Result<Port100, DriverError> {
    open_port100()
}

/// Builds the 212F remote target used for initiator exchanges.
pub(crate) fn remote_target_212f() -> Result<RemoteTarget, UnsupportedTargetError> {
    RemoteTarget::new("212F")
}

/// Builds the 212F local target used for emulation.
pub(crate) fn local_target_212f() -> Result<LocalTarget, UnsupportedTargetError> {
    LocalTarget::new("212F")
}
