//! FPGA pin muxing, the SPI3 command master, and the SPI4 SSC slave.

use at32_spl_sys::{
    GPIO_A, GPIO_B, GPIO_C, GPIO_PULL_DOWN, GPIO_PULL_NONE, GPIO_PULL_UP, SpiInitType,
    crm_periph_clock_enable, spi_enable, spi_i2s_dma_receiver_enable, spi_i2s_reset, spi_init,
    spi_ti_mode_enable, spl_gpio_clock_enable, spl_gpio_mux, spl_gpio_mux_init,
    spl_gpio_output_init, spl_gpio_set,
};
use core::ffi::c_void;

use crate::vendor::{CRM_SPI3_PERIPH_CLOCK, CRM_SPI4_PERIPH_CLOCK, SPI3_BASE, SPI4_BASE, SPL_TRUE};

/// Command chip select on PA15. The Gowin JTAG loader shares this pin as TMS.
pub(crate) const CMD_CS: u32 = 1 << 15;

/// Configures the FPGA switch, SSC pins, and command SPI pins.
///
/// Runs after loading the bitstream, because the Gowin JTAG loader shares the
/// command-pin pins.
pub(crate) fn board_fpga_pins_init() {
    const FPGA_SWITCH: u32 = 1 << 5;
    const SSC_FRAME: u32 = 1 << 6;
    const SSC_CLK: u32 = 1 << 7;
    const SSC_DOUT: u32 = 1 << 8;
    const SSC_DIN: u32 = 1 << 9;
    const CMD_SCK: u32 = 1 << 10;
    const CMD_MISO: u32 = 1 << 11;
    const CMD_MOSI: u32 = 1 << 12;

    unsafe {
        spl_gpio_clock_enable(GPIO_B);
        spl_gpio_set(GPIO_B, FPGA_SWITCH);
        spl_gpio_output_init(GPIO_B, FPGA_SWITCH, 0, GPIO_PULL_NONE);

        spl_gpio_mux_init(GPIO_B, SSC_FRAME, GPIO_PULL_DOWN);
        spl_gpio_mux(GPIO_B, 6, 6);
        spl_gpio_mux_init(GPIO_B, SSC_CLK, GPIO_PULL_DOWN);
        spl_gpio_mux(GPIO_B, 7, 6);
        spl_gpio_mux_init(GPIO_B, SSC_DOUT, GPIO_PULL_DOWN);
        spl_gpio_mux(GPIO_B, 8, 6);
        spl_gpio_mux_init(GPIO_B, SSC_DIN, GPIO_PULL_UP);
        spl_gpio_mux(GPIO_B, 9, 6);

        spl_gpio_clock_enable(GPIO_A);
        spl_gpio_clock_enable(GPIO_C);

        spl_gpio_mux_init(GPIO_C, CMD_SCK, GPIO_PULL_NONE);
        spl_gpio_mux(GPIO_C, 10, 6);
        spl_gpio_mux_init(GPIO_C, CMD_MISO, GPIO_PULL_NONE);
        spl_gpio_mux(GPIO_C, 11, 6);
        spl_gpio_mux_init(GPIO_C, CMD_MOSI, GPIO_PULL_NONE);
        spl_gpio_mux(GPIO_C, 12, 6);

        spl_gpio_set(GPIO_A, CMD_CS);
        spl_gpio_output_init(GPIO_A, CMD_CS, 0, GPIO_PULL_NONE);
    }
}

/// Configures the SPI3 command master and the SPI4 SSC slave.
///
/// `width` is the SSC word width in bytes: 2 selects 16-bit frames, anything
/// else selects 8-bit frames.
pub(crate) fn board_fpga_spi_init(width: u8) {
    /* spi_*_type values from at32f435_437_spi.h. The vendor enum fields are
     * one byte each on this target. */
    const SPI_TRANSMIT_FULL_DUPLEX: u8 = 0x00;
    const SPI_MODE_SLAVE: u8 = 0x00;
    const SPI_MODE_MASTER: u8 = 0x01;
    const SPI_MCLK_DIV_4: u8 = 0x01;
    const SPI_MCLK_DIV_8: u8 = 0x02;
    const SPI_FIRST_BIT_MSB: u8 = 0x00;
    const SPI_FIRST_BIT_LSB: u8 = 0x01;
    const SPI_FRAME_8BIT: u8 = 0x00;
    const SPI_FRAME_16BIT: u8 = 0x01;
    const SPI_CLOCK_POLARITY_LOW: u8 = 0x00;
    const SPI_CLOCK_PHASE_1EDGE: u8 = 0x00;
    const SPI_CS_SOFTWARE_MODE: u8 = 0x01;

    unsafe {
        /* Command SPI: SPI3 master, full duplex, MCLK / 4, MSB first, 16-bit
         * words, software CS. `cmd_send` drives CS itself. */
        crm_periph_clock_enable(CRM_SPI3_PERIPH_CLOCK, SPL_TRUE);
        let mut command = SpiInitType {
            transmission_mode: SPI_TRANSMIT_FULL_DUPLEX,
            master_slave_mode: SPI_MODE_MASTER,
            mclk_freq_division: SPI_MCLK_DIV_4,
            first_bit_transmission: SPI_FIRST_BIT_MSB,
            frame_bit_num: SPI_FRAME_16BIT,
            clock_polarity: SPI_CLOCK_POLARITY_LOW,
            clock_phase: SPI_CLOCK_PHASE_1EDGE,
            cs_mode_selection: SPI_CS_SOFTWARE_MODE,
        };
        spi_init(SPI3_BASE as *mut c_void, &mut command);
        spi_enable(SPI3_BASE as *mut c_void, SPL_TRUE);

        /* SSC: SPI4 slave, full duplex, MCLK / 8, 16-bit samples in sniffer
         * mode and 8-bit samples otherwise, TI mode, DMA receiver. FeliCa and
         * the sniffer both deliver LSB-first samples. */
        crm_periph_clock_enable(CRM_SPI4_PERIPH_CLOCK, SPL_TRUE);
        let mut ssc = SpiInitType {
            transmission_mode: SPI_TRANSMIT_FULL_DUPLEX,
            master_slave_mode: SPI_MODE_SLAVE,
            mclk_freq_division: SPI_MCLK_DIV_8,
            first_bit_transmission: SPI_FIRST_BIT_LSB,
            frame_bit_num: if width == 2 {
                SPI_FRAME_16BIT
            } else {
                SPI_FRAME_8BIT
            },
            clock_polarity: SPI_CLOCK_POLARITY_LOW,
            clock_phase: SPI_CLOCK_PHASE_1EDGE,
            cs_mode_selection: SPI_CS_SOFTWARE_MODE,
        };
        spi_i2s_reset(SPI4_BASE as *mut c_void);
        spi_init(SPI4_BASE as *mut c_void, &mut ssc);
        spi_ti_mode_enable(SPI4_BASE as *mut c_void, SPL_TRUE);
        spi_i2s_dma_receiver_enable(SPI4_BASE as *mut c_void, SPL_TRUE);
        spi_enable(SPI4_BASE as *mut c_void, SPL_TRUE);
    }
}
