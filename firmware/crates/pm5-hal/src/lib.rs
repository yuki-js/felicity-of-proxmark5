#![no_std]
//! Hardware traits exposed by the system layer.
//!
//! The userland code talks to these traits; it does not see the AT32 SPL or
//! the C shims.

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

/// Millisecond delay.
pub trait Clock {
    /// Busy-waits for at least `ms` milliseconds.
    fn delay_ms(&mut self, ms: u32);
}

/// USB CDC byte pipe.
pub trait Usb {
    /// Non-blocking read. Returns the number of bytes copied.
    fn read(&mut self, buf: &mut [u8]) -> usize;

    /// Writes a frame to the host. Returns false on failure.
    fn write(&mut self, data: &[u8]) -> bool;

    /// Returns true when the host has configured the CDC interface.
    fn connected(&mut self) -> bool;
}

/// Board button.
pub trait Button {
    /// Returns true while the button is pressed.
    fn pressed(&mut self) -> bool;
}

/// Reset into the PM5 bootrom.
pub trait Reboot {
    /// Requests the bootrom flash mode and resets. Does not return.
    fn reboot_to_bootloader(&mut self) -> !;
}

/// PM5 power control.
pub trait Power {
    /// Drives the power latch low and does not return.
    fn power_off(&mut self) -> !;
}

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

/// ISO18092 HF reader transport.
///
/// This trait knows nothing about FeliCa frames. The application supplies the
/// preamble, frame, and trailing bytes, and parses the reply.
pub trait Iso18092 {
    /// Turns the HF field on without modulation.
    fn field_on(&mut self) -> bool;

    /// Turns the HF field off.
    fn field_off(&mut self);

    /// Sends a complete request and captures the raw SSC reply.
    ///
    /// Returns the number of bytes written to `rx`, or `None` on FPGA/SPI
    /// setup failure. A successful transaction with no card answer returns
    /// `Some(0)`.
    fn transceive(&mut self, tx: &[u8], rx: &mut [u8]) -> Option<usize>;
}

/// ISO18092 target (card) transport.
///
/// The application owns FeliCa framing and timing. The system only starts
/// target listen mode, reads demodulated bytes with the SSC clock, and sends
/// caller-supplied bytes by load modulation at a caller-supplied clock.
pub trait FelicaTarget {
    /// Starts target listen mode without driving our own field.
    fn target_start(&mut self) -> bool;

    /// Reads one demodulated SSC byte and the clock at the read.
    fn target_read(&mut self) -> Option<(u8, u32)>;

    /// Returns the current SSC clock.
    fn target_clock(&mut self) -> u32;

    /// Waits until `start_clock` and sends the target response.
    fn target_send_at(&mut self, start_clock: u32, tx: &[u8]) -> bool;

    /// Stops target mode.
    fn target_stop(&mut self);
}
