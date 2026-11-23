//! Hardware boundary for the RF path.
//!
//! The BSP implements these traits. The protocol codecs only see bytes,
//! field state, and time; nothing here knows about FeliCa or ISO14443.
//! Keeping the boundary this narrow is what lets the FeliCa, ISO14443A,
//! and ISO14443B implementations stay independent.

/// RF mode selected by the host command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfMode {
    /// FeliCa / ISO18092 at 212 kbps.
    Felica212,
    /// ISO14443A at 106 kbps.
    Iso14443a106,
    /// ISO14443B at 106 kbps.
    Iso14443b106,
}

/// Errors reported by the RF transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfError {
    /// The transmitter was not ready before the timeout.
    Busy,
    /// No response arrived before the timeout.
    Timeout,
    /// The FPGA or SSC reported a hardware failure.
    Hardware,
    /// The requested mode or operation is not implemented.
    Unsupported,
}

/// Byte-oriented SSC transport.
///
/// The FPGA clocks the SSC; the BSP only moves bytes. The protocol codec
/// owns framing, sync, and CRC.
pub trait SscBus {
    /// Returns true when the transmit register can accept a byte.
    fn tx_ready(&mut self) -> bool;

    /// Writes one byte, waiting for the transmit register if necessary.
    fn write_byte(&mut self, byte: u8) -> Result<(), RfError>;

    /// Reads one byte if the receive register has data.
    fn read_byte(&mut self) -> Option<u8>;
}

/// Field and reader/listener mode control.
pub trait Field {
    /// Turns the field on in reader mode for `mode`.
    fn on(&mut self, mode: RfMode) -> Result<(), RfError>;

    /// Keeps the field on but disables modulation, so the FPGA can listen.
    fn listen(&mut self, mode: RfMode) -> Result<(), RfError>;

    /// Turns the field off.
    fn off(&mut self) -> Result<(), RfError>;
}

/// Time source used for the protocol guard times.
pub trait Clock {
    /// Blocks for at least `ms` milliseconds.
    fn delay_ms(&mut self, ms: u32);

    /// Returns the free-running SSC tick counter.
    fn ssc_tick(&self) -> u32;
}
