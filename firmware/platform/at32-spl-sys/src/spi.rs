//! SPI setup from `at32f435_437_spi.h`.

use core::ffi::c_void;

/// Layout of `spi_init_type` from `at32f435_437_spi.h`, in field order.
///
/// arm-none-eabi-gcc uses short enums, so every field of the vendor struct is
/// one byte and the whole struct is 8 bytes, not eight 32-bit enums.
/// `shim/spl_glue.c` checks this layout against the vendor header.
#[repr(C)]
pub struct SpiInitType {
    /// Transmission mode (`spi_transmission_mode_type`).
    pub transmission_mode: u8,
    /// Master or slave mode (`spi_master_slave_mode_type`).
    pub master_slave_mode: u8,
    /// Master clock frequency division (`spi_mclk_freq_div_type`).
    pub mclk_freq_division: u8,
    /// MSB-first or LSB-first (`spi_first_bit_type`).
    pub first_bit_transmission: u8,
    /// 8-bit or 16-bit frames (`spi_frame_bit_num_type`).
    pub frame_bit_num: u8,
    /// Clock polarity (`spi_clock_polarity_type`).
    pub clock_polarity: u8,
    /// Clock phase (`spi_clock_phase_type`).
    pub clock_phase: u8,
    /// Hardware or software chip select (`spi_cs_mode_type`).
    pub cs_mode_selection: u8,
}

const _: () = assert!(core::mem::size_of::<SpiInitType>() == 8);
const _: () = assert!(core::mem::align_of::<SpiInitType>() == 1);
const _: () = assert!(core::mem::offset_of!(SpiInitType, master_slave_mode) == 1);
const _: () = assert!(core::mem::offset_of!(SpiInitType, mclk_freq_division) == 2);
const _: () = assert!(core::mem::offset_of!(SpiInitType, first_bit_transmission) == 3);
const _: () = assert!(core::mem::offset_of!(SpiInitType, frame_bit_num) == 4);
const _: () = assert!(core::mem::offset_of!(SpiInitType, clock_polarity) == 5);
const _: () = assert!(core::mem::offset_of!(SpiInitType, clock_phase) == 6);
const _: () = assert!(core::mem::offset_of!(SpiInitType, cs_mode_selection) == 7);

unsafe extern "C" {
    /// `void spi_i2s_reset(spi_type *spi_x)` in at32f435_437_spi.c.
    pub fn spi_i2s_reset(spi: *mut c_void);

    /// `void spi_init(spi_type *spi_x, spi_init_type *spi_init_struct)` in
    /// at32f435_437_spi.c.
    pub fn spi_init(spi: *mut c_void, init: *mut SpiInitType);

    /// `void spi_ti_mode_enable(spi_type *spi_x, confirm_state new_state)` in
    /// at32f435_437_spi.c.
    pub fn spi_ti_mode_enable(spi: *mut c_void, state: u32);

    /// `void spi_i2s_dma_receiver_enable(spi_type *spi_x, confirm_state
    /// new_state)` in at32f435_437_spi.c.
    pub fn spi_i2s_dma_receiver_enable(spi: *mut c_void, state: u32);

    /// `void spi_enable(spi_type *spi_x, confirm_state new_state)` in
    /// at32f435_437_spi.c.
    pub fn spi_enable(spi: *mut c_void, state: u32);
}
