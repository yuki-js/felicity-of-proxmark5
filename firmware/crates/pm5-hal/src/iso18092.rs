//! ISO18092 reader and target transports.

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
