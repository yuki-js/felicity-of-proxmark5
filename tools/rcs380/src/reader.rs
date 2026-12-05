//! Port-100 opening and the PM5 FeliCa target profile values shared by the
//! commands.

use std::io::{self, Error, ErrorKind};
use std::sync::OnceLock;
use std::time::Duration;

use felica::driver::errors::DriverError;
use felica::driver::port100::Device;
use felica::transport::Transport;
use felica::{LocalTarget, RemoteTarget, UnsupportedTargetError};
use log::debug;
use rusb::{Direction, GlobalContext};

/// Fixed profile IDm used by the PM5 FeliCa target emulator.
pub(crate) const TARGET_IDM: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
/// Fixed profile PMm used by the PM5 FeliCa target emulator.
pub(crate) const TARGET_PMM: [u8; 8] = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
/// System code of the fixed target card profile.
pub(crate) const TARGET_SYSTEM_CODE: u16 = 0x0123;

const SONY_VENDOR_ID: u16 = 0x054C;
const PORT100_PRODUCT_IDS: [u16; 3] = [0x06C1, 0x06C2, 0x06C3];
const DEFAULT_TIMEOUT: Duration = Duration::from_millis(100);

static CLI_SELECTOR: OnceLock<Option<UsbSelector>> = OnceLock::new();

/// Selects a specific RC-S380 by USB bus and device address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UsbSelector {
    pub bus: u8,
    pub addr: u8,
}

impl UsbSelector {
    /// Parses `bus:addr` (for example `001:017` or `1:17`).
    pub(crate) fn parse(spec: &str) -> Result<Self, String> {
        let (bus, addr) = spec
            .split_once(':')
            .or_else(|| spec.split_once('.'))
            .ok_or_else(|| format!("invalid USB selector {spec:?}; expected bus:addr (for example 001:017)"))?;
        let bus = bus
            .parse::<u8>()
            .map_err(|_| format!("invalid USB bus {bus:?} in selector {spec:?}"))?;
        let addr = addr
            .parse::<u8>()
            .map_err(|_| format!("invalid USB device address {addr:?} in selector {spec:?}"))?;
        Ok(Self { bus, addr })
    }
}

impl std::fmt::Display for UsbSelector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:03}:{:03}", self.bus, self.addr)
    }
}

/// Stores the selector chosen on the command line. The environment variable is
/// used only when no command-line selector was stored.
pub(crate) fn set_cli_selector(selector: Option<UsbSelector>) {
    let _ = CLI_SELECTOR.set(selector);
}

fn selector_from_env() -> Option<UsbSelector> {
    let spec = std::env::var("RCS380_USB").ok()?;
    match UsbSelector::parse(&spec) {
        Ok(selector) => Some(selector),
        Err(err) => {
            eprintln!("warning: ignoring RCS380_USB={spec:?}: {err}");
            None
        }
    }
}

fn active_selector() -> Option<UsbSelector> {
    match CLI_SELECTOR.get().copied() {
        Some(Some(selector)) => Some(selector),
        Some(None) | None => selector_from_env(),
    }
}

/// The concrete Port-100 device returned by [`open_device`].
pub(crate) type Port100 = Device<BusTransport>;

/// Opens the attached Port-100 (RC-S380) reader.
///
/// Selection order: command-line `--usb`, then `RCS380_USB`, then the first
/// matching RC-S380 found.
pub(crate) fn open_device() -> Result<Port100, DriverError> {
    let selector = active_selector();
    let transport = BusTransport::open(selector).map_err(DriverError::Io)?;
    felica::driver::port100::init(transport)
}

/// Builds the 212F remote target used for initiator exchanges.
pub(crate) fn remote_target_212f() -> Result<RemoteTarget, UnsupportedTargetError> {
    RemoteTarget::new("212F")
}

/// Builds the 212F local target used for emulation.
pub(crate) fn local_target_212f() -> Result<LocalTarget, UnsupportedTargetError> {
    LocalTarget::new("212F")
}

/// USB bulk transport for a selected RC-S380.
pub(crate) struct BusTransport {
    handle: Option<rusb::DeviceHandle<GlobalContext>>,
    in_ep: u8,
    out_ep: u8,
    max_packet_size: u16,
    interface: u8,
    manufacturer: Option<String>,
    product: Option<String>,
    bus: u8,
    addr: u8,
}

impl BusTransport {
    fn open(selector: Option<UsbSelector>) -> io::Result<Self> {
        let devices = rusb::devices().map_err(rusb_to_io)?;
        let mut selected = None;

        for dev in devices.iter() {
            let Ok(desc) = dev.device_descriptor() else {
                continue;
            };
            if desc.vendor_id() != SONY_VENDOR_ID
                || !PORT100_PRODUCT_IDS.contains(&desc.product_id())
            {
                continue;
            }
            let bus = dev.bus_number();
            let addr = dev.address();
            if let Some(wanted) = selector {
                if bus != wanted.bus || addr != wanted.addr {
                    continue;
                }
            }
            selected = Some((dev, desc, bus, addr));
            break;
        }

        let Some((dev, desc, bus, addr)) = selected else {
            return Err(match selector {
                Some(wanted) => Error::new(
                    ErrorKind::NotFound,
                    format!("RC-S380 not found at USB {wanted}"),
                ),
                None => Error::new(ErrorKind::NotFound, "RC-S380 not found"),
            });
        };

        let handle = dev.open().map_err(rusb_to_io)?;
        let config = dev.config_descriptor(0).map_err(rusb_to_io)?;

        let mut interface_number = None;
        let mut in_ep = None;
        let mut out_ep = None;
        let mut max_packet = 0u16;
        'outer: for iface in config.interfaces() {
            for d in iface.descriptors() {
                for ep in d.endpoint_descriptors() {
                    if ep.transfer_type() != rusb::TransferType::Bulk {
                        continue;
                    }
                    match ep.direction() {
                        Direction::In if in_ep.is_none() => {
                            in_ep = Some(ep.address());
                            max_packet = ep.max_packet_size();
                        }
                        Direction::Out if out_ep.is_none() => {
                            out_ep = Some(ep.address());
                            if max_packet == 0 {
                                max_packet = ep.max_packet_size();
                            }
                        }
                        _ => {}
                    }
                }
                if in_ep.is_some() && out_ep.is_some() {
                    interface_number = Some(d.interface_number());
                    break 'outer;
                }
            }
        }

        let in_ep = in_ep.ok_or_else(|| Error::other("missing bulk IN endpoint"))?;
        let out_ep = out_ep.ok_or_else(|| Error::other("missing bulk OUT endpoint"))?;
        let interface = interface_number.unwrap_or(0);

        if handle.kernel_driver_active(interface).unwrap_or(false) {
            if let Err(err) = handle.detach_kernel_driver(interface) {
                debug!("failed to detach kernel driver: {err:?}");
            }
        }
        let needs_configuration = match handle.active_configuration() {
            Ok(active) => active != config.number(),
            Err(err) => {
                debug!("failed to read active configuration: {err:?}");
                true
            }
        };
        if needs_configuration {
            if let Err(err) = handle.set_active_configuration(config.number()) {
                debug!("failed to set active configuration: {err:?}");
            }
        }
        handle.claim_interface(interface).map_err(rusb_to_io)?;

        let manufacturer = desc
            .manufacturer_string_index()
            .and_then(|idx| handle.read_string_descriptor_ascii(idx).ok());
        let product = desc
            .product_string_index()
            .and_then(|idx| handle.read_string_descriptor_ascii(idx).ok());

        eprintln!("using RC-S380 at USB {bus:03}:{addr:03}");

        Ok(Self {
            handle: Some(handle),
            in_ep,
            out_ep,
            max_packet_size: max_packet,
            interface,
            manufacturer,
            product,
            bus,
            addr,
        })
    }

    #[allow(dead_code)]
    pub(crate) fn usb_location(&self) -> String {
        format!("{:03}:{:03}", self.bus, self.addr)
    }
}

impl Transport for BusTransport {
    fn write(&mut self, data: &[u8]) -> io::Result<()> {
        let handle = self
            .handle
            .as_mut()
            .ok_or_else(|| Error::new(ErrorKind::NotConnected, "USB handle closed"))?;
        debug!("USB write {} bytes to ep {:02x}", data.len(), self.out_ep);
        handle
            .write_bulk(self.out_ep, data, DEFAULT_TIMEOUT)
            .map_err(rusb_to_io)?;
        if self.max_packet_size > 0 && (data.len() as u16).is_multiple_of(self.max_packet_size) {
            handle
                .write_bulk(self.out_ep, &[], DEFAULT_TIMEOUT)
                .map_err(rusb_to_io)?;
        }
        Ok(())
    }

    fn read(&mut self, timeout: Duration) -> io::Result<Vec<u8>> {
        let handle = self
            .handle
            .as_mut()
            .ok_or_else(|| Error::new(ErrorKind::NotConnected, "USB handle closed"))?;
        let mut buffer = [0u8; 512];
        let len = match handle.read_bulk(self.in_ep, &mut buffer, timeout) {
            Ok(len) => {
                debug!(
                    "USB read {} bytes from ep {:02x} (timeout {:?})",
                    len, self.in_ep, timeout
                );
                len
            }
            Err(err) => {
                debug!("USB read error: {:?}", err);
                return Err(rusb_to_io_error(err));
            }
        };
        if len == 0 {
            return Err(Error::new(
                ErrorKind::UnexpectedEof,
                "USB bulk read returned zero",
            ));
        }
        Ok(buffer[..len].to_vec())
    }

    fn close(&mut self) -> io::Result<()> {
        if let Some(handle) = self.handle.take() {
            let _ = handle.release_interface(self.interface);
        }
        Ok(())
    }

    fn manufacturer_name(&self) -> Option<&str> {
        self.manufacturer.as_deref()
    }

    fn product_name(&self) -> Option<&str> {
        self.product.as_deref()
    }
}

impl Drop for BusTransport {
    fn drop(&mut self) {
        if let Err(err) = self.close() {
            debug!("failed to close USB transport: {err}");
        }
    }
}

fn rusb_to_io(err: rusb::Error) -> io::Error {
    match err {
        rusb::Error::Timeout => Error::new(ErrorKind::TimedOut, err),
        rusb::Error::NoDevice => Error::new(ErrorKind::NotFound, err),
        rusb::Error::Access => Error::new(ErrorKind::PermissionDenied, err),
        other => Error::other(other),
    }
}

fn rusb_to_io_error(err: rusb::Error) -> io::Error {
    rusb_to_io(err)
}
