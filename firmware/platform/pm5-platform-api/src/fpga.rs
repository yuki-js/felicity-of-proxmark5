//! Gowin FPGA identification and SSC test access.

/// Gowin FPGA identification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FpgaInfo {
    /// Gowin IDCODE.
    pub idcode: u32,
    /// Gowin USERCODE.
    pub usercode: u32,
    /// Raw Gowin status register.
    pub status: u32,
}

/// A short SSC capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SscCapture {
    /// Bytes captured from the SSC/DMA path.
    pub captured: u16,
    /// Bytes still remaining in the DMA buffer.
    pub remaining: u16,
    /// The first 32 captured bytes.
    pub sample: [u8; 32],
}

/// FPGA bitstream load, Gowin JTAG, and SSC access.
pub trait Fpga {
    /// Loads the FPGA bitstream if needed and reads the Gowin IDCODE,
    /// USERCODE, and status register.
    fn fpga_info(&mut self) -> Option<FpgaInfo>;

    /// Configures the FPGA for one SSC test mode and captures a short window.
    fn ssc_test(&mut self, mode: u8) -> Option<SscCapture>;

    /// Sets the PM5 BOOST PWM low-count (12 bits).
    fn set_pwm(&mut self, duty: u16) -> bool;
}
