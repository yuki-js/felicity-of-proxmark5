#![no_std]
//! PM5 FPGA bitstream load, Gowin JTAG, and SSC hardware shim.
//!
//! The bitstream is embedded in the application image. The C side owns the
//! Gowin JTAG bit-banger, the FPGA command SPI, and the SSC/DMA capture.
//! Protocol framing and parsing stay in Rust.

/// PM5 FPGA bitstream (Gowin GW1NR-9, from the pinned upstream resource).
pub static BITSTREAM: &[u8] = include_bytes!("../bitstream/fpga_pm5.bin");

unsafe extern "C" {
    fn fpga_set_bitstream(data: *const u8, len: u32);
    fn fpga_load() -> i32;
    fn fpga_read_info(idcode: *mut u32, usercode: *mut u32, status: *mut u32) -> i32;
    fn fpga_hf_init() -> i32;
    fn fpga_hf_field_on() -> i32;
    fn fpga_hf_transceive(
        tx: *const u8,
        tx_len: u16,
        rx: *mut u8,
        max_len: u16,
        out_len: *mut u16,
    ) -> i32;
    fn fpga_hf_field_off();
    fn fpga_ssc_test(
        mode: u8,
        captured: *mut u16,
        remaining: *mut u16,
        sample: *mut u8,
        sample_len: u16,
    ) -> i32;
}

/// Registers the embedded bitstream with the C loader. Call once before any
/// FPGA operation.
pub fn init() {
    unsafe {
        fpga_set_bitstream(BITSTREAM.as_ptr(), BITSTREAM.len() as u32);
    }
}

/// Loads the bitstream into the FPGA SRAM if it is not loaded yet.
pub fn load() -> bool {
    unsafe { fpga_load() == 0 }
}

/// Reads the Gowin IDCODE, USERCODE, and status register.
pub fn info() -> Option<(u32, u32, u32)> {
    let mut idcode = 0;
    let mut usercode = 0;
    let mut status = 0xffff_ffff;
    let rc = unsafe { fpga_read_info(&mut idcode, &mut usercode, &mut status) };
    if rc == 0 {
        Some((idcode, usercode, status))
    } else {
        None
    }
}

/// Initialises the HF pins, command SPI, and SSC.
pub fn hf_init() -> bool {
    unsafe { fpga_hf_init() == 0 }
}

/// Turns the HF field on without modulation and starts the SSC clock.
pub fn hf_field_on() -> bool {
    unsafe { fpga_hf_field_on() == 0 }
}

/// Sends a complete ISO18092 request and captures the raw SSC reply.
///
/// The caller supplies the preamble, the frame, and any trailing bytes. The
/// shim does not know the protocol. A successful transaction with no card
/// answer returns `Some(0)`.
pub fn hf_transceive(tx: &[u8], rx: &mut [u8]) -> Option<usize> {
    if tx.is_empty()
        || tx.len() > u16::MAX as usize
        || rx.is_empty()
        || rx.len() > u16::MAX as usize
    {
        return None;
    }
    let mut out_len = 0u16;
    let rc = unsafe {
        fpga_hf_transceive(
            tx.as_ptr(),
            tx.len() as u16,
            rx.as_mut_ptr(),
            rx.len() as u16,
            &mut out_len,
        )
    };
    if rc == 0 {
        Some((out_len as usize).min(rx.len()))
    } else {
        None
    }
}

/// Turns the HF field off.
pub fn hf_field_off() {
    unsafe { fpga_hf_field_off() }
}

/// Runs one SSC capture. Returns `(captured, remaining)` and fills `sample`.
pub fn ssc_test(mode: u8, sample: &mut [u8; 32]) -> Option<(u16, u16)> {
    let mut captured = 0;
    let mut remaining = 0;
    let rc = unsafe {
        fpga_ssc_test(
            mode,
            &mut captured,
            &mut remaining,
            sample.as_mut_ptr(),
            sample.len() as u16,
        )
    };
    if rc == 0 {
        Some((captured, remaining))
    } else {
        None
    }
}
