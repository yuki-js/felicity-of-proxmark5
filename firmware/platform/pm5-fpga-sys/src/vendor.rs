//! AT32 vendor header values for the SPI3 command master, the SPI4 SSC
//! slave, DMA1 channel 1, and TMR2, plus the volatile register accessors.
//!
//! `shim/fpga_ssc.c` checks the peripheral bases, the register offsets, and
//! the flag bits against the vendor headers at compile time.

/// Register bases from `at32f435_437.h`.
pub(crate) const SPI3_BASE: usize = 0x4000_3C00;
pub(crate) const SPI4_BASE: usize = 0x4001_3400;
pub(crate) const TMR2_BASE: usize = 0x4000_0000;
pub(crate) const DMA1_BASE: usize = 0x4002_6400;
pub(crate) const DMA1_CHANNEL1_BASE: usize = DMA1_BASE + 0x08;
pub(crate) const DMA1MUX_CHANNEL1_BASE: usize = DMA1_BASE + 0x104;

/// Register offsets inside `spi_type`, `dma_type`, `dma_channel_type`, and
/// `tmr_type` from the vendor headers.
pub(crate) const SPI3_STS: usize = SPI3_BASE + 0x08;
pub(crate) const SPI3_DT: usize = SPI3_BASE + 0x0C;
pub(crate) const SSC_CTRL1: usize = SPI4_BASE + 0x00;
pub(crate) const SSC_STS: usize = SPI4_BASE + 0x08;
pub(crate) const SSC_DT: usize = SPI4_BASE + 0x0C;
pub(crate) const DMA_STS: usize = DMA1_BASE + 0x00;
pub(crate) const DMA_CLR: usize = DMA1_BASE + 0x04;
pub(crate) const DMA_CHANNEL_CTRL: usize = DMA1_CHANNEL1_BASE + 0x00;
pub(crate) const DMA_CHANNEL_DTCNT: usize = DMA1_CHANNEL1_BASE + 0x04;
pub(crate) const TMR2_CVAL: usize = TMR2_BASE + 0x24;

/// `ctrl1_bit.spien` in `spi_type` (bit 6 of `ctrl1`).
pub(crate) const SPI_CTRL1_SPIEN: u32 = 1 << 6;
/// `SPI_I2S_RDBF_FLAG` in `at32f435_437_spi.h`.
pub(crate) const SPI_STS_RDBF: u32 = 0x0001;
/// `SPI_I2S_TDBE_FLAG` in `at32f435_437_spi.h`.
pub(crate) const SPI_STS_TDBE: u32 = 0x0002;
/// `SPI_I2S_BF_FLAG` in `at32f435_437_spi.h`.
pub(crate) const SPI_STS_BF: u32 = 0x0080;
/// `ctrl_bit.chen` in `dma_channel_type` (bit 0 of `ctrl`).
pub(crate) const DMA_CHANNEL_CTRL_CHEN: u32 = 1 << 0;
/// `DMA1_FDT1_FLAG` in `at32f435_437_dma.h`: DMA1 channel 1 full transfer.
pub(crate) const DMA1_FDT1_FLAG: u32 = 0x0000_0002;

/// `CRM_SPI3_PERIPH_CLOCK` in `at32f435_437_crm.h`: MAKE_VALUE(0x40, 15).
pub(crate) const CRM_SPI3_PERIPH_CLOCK: u32 = 0x0040_000F;
/// `CRM_SPI4_PERIPH_CLOCK` in `at32f435_437_crm.h`: MAKE_VALUE(0x44, 13).
pub(crate) const CRM_SPI4_PERIPH_CLOCK: u32 = 0x0044_000D;
/// `CRM_GPIOB_PERIPH_CLOCK` in `at32f435_437_crm.h`: MAKE_VALUE(0x30, 1).
pub(crate) const CRM_GPIOB_PERIPH_CLOCK: u32 = 0x0030_0001;
/// `CRM_TMR2_PERIPH_CLOCK` in `at32f435_437_crm.h`: MAKE_VALUE(0x40, 0).
pub(crate) const CRM_TMR2_PERIPH_CLOCK: u32 = 0x0040_0000;
/// `CRM_DMA1_PERIPH_CLOCK` in `at32f435_437_crm.h`: MAKE_VALUE(0x30, 22).
pub(crate) const CRM_DMA1_PERIPH_CLOCK: u32 = 0x0030_0016;

/// `confirm_state` from `at32f435_437.h`. The vendor enum is one byte in the
/// init structs and an int-width argument in the SPL functions.
pub(crate) const SPL_TRUE: u32 = 1;

/// `DMAMUX_DMAREQ_ID_SPI4_RX` in `at32f435_437_dma.h`.
pub(crate) const DMAMUX_DMAREQ_ID_SPI4_RX: u32 = 0x6A;
/// `DMA_PRIORITY_HIGH` in `at32f435_437_dma.h`.
pub(crate) const DMA_PRIORITY_HIGH: u8 = 0x02;
/// `DMA_*_DATA_WIDTH_BYTE` in `at32f435_437_dma.h`.
pub(crate) const DMA_DATA_WIDTH_BYTE: u8 = 0x00;
/// `DMA_*_DATA_WIDTH_HALFWORD` in `at32f435_437_dma.h`.
pub(crate) const DMA_DATA_WIDTH_HALFWORD: u8 = 0x01;

/// `TMR_SELECT_CHANNEL_2` in `at32f435_437_tmr.h`.
pub(crate) const TMR_SELECT_CHANNEL_2: u8 = 0x02;
/// `TMR_INPUT_RISING_EDGE` in `at32f435_437_tmr.h`.
pub(crate) const TMR_INPUT_RISING_EDGE: u8 = 0x00;
/// `TMR_CC_CHANNEL_MAPPED_DIRECT` in `at32f435_437_tmr.h`.
pub(crate) const TMR_CC_CHANNEL_MAPPED_DIRECT: u8 = 0x01;
/// `TMR_CHANNEL_INPUT_DIV_1` in `at32f435_437_tmr.h`.
pub(crate) const TMR_CHANNEL_INPUT_DIV_1: u32 = 0x00;
/// `TMR_SUB_INPUT_SEL_C2DF2` in `at32f435_437_tmr.h`.
pub(crate) const TMR_SUB_INPUT_SEL_C2DF2: u32 = 0x06;
/// `TMR_SUB_EXTERNAL_CLOCK_MODE_A` in `at32f435_437_tmr.h`.
pub(crate) const TMR_SUB_EXTERNAL_CLOCK_MODE_A: u32 = 0x07;
/// `TMR_COUNT_UP` in `at32f435_437_tmr.h`.
pub(crate) const TMR_COUNT_UP: u32 = 0x00;

/// Reads one 32-bit peripheral register.
///
/// Every caller names a register that `shim/fpga_ssc.c` checks against the
/// vendor headers, so the address is valid and aligned.
#[inline(always)]
pub(crate) fn reg_read(address: usize) -> u32 {
    unsafe { core::ptr::read_volatile(address as *const u32) }
}

/// Writes one 32-bit peripheral register.
#[inline(always)]
pub(crate) fn reg_write(address: usize, value: u32) {
    unsafe { core::ptr::write_volatile(address as *mut u32, value) }
}
