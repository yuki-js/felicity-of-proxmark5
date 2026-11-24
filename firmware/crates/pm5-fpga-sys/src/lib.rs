#![no_std]
//! PM5 FPGA bitstream load, Gowin JTAG, and generic HF transport.
//!
//! The bitstream is embedded in the application image. The Gowin JTAG
//! bit-banger and the SSC command/DMA primitives remain vendor C; the load
//! sequence, SPI setup, HF field policy, and protocol framing are Rust.

use at32_spl_sys::{
    GPIO_A, GPIO_B, GPIO_C, GPIO_D, GPIO_PULL_DOWN, GPIO_PULL_NONE, GPIO_PULL_UP,
    crm_clkout_div_set, crm_clock_out1_set, crm_periph_clock_enable, spl_gpio_clock_enable,
    spl_gpio_input_init, spl_gpio_mux, spl_gpio_mux_init, spl_gpio_output_init, spl_gpio_set,
};
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, Ordering};

/// PM5 FPGA bitstream (Gowin GW1NR-9, from the pinned upstream resource).
pub static BITSTREAM: &[u8] = include_bytes!("../bitstream/fpga_pm5.bin");

const GOWIN_JTAG_OK: u32 = 0;
const PA15: u32 = 1 << 15;
const PC10: u32 = 1 << 10;
const PC11: u32 = 1 << 11;
const PC12: u32 = 1 << 12;
const PD2: u32 = 1 << 2;
const PA8: u32 = 1 << 8;

static FPGA_LOADED: AtomicBool = AtomicBool::new(false);

/// Layout of `gowin_config_ctx_t` from `fpga_gw_jtag.h`.
#[repr(C)]
struct GowinConfigCtx {
    x_page_buf: [u8; 256],
    tx_pos: u32,
    tx_total: u32,
    is_cfg_sram: bool,
    status: u32,
}

const _: () = assert!(core::mem::size_of::<GowinConfigCtx>() == 272);

unsafe extern "C" {
    fn gowin_jtag_start_config(ctx: *mut GowinConfigCtx);
    fn gowin_jtag_config_write(data: *mut u8, len: u32, ctx: *mut GowinConfigCtx);
    fn gowin_jtag_stop_config(ctx: *mut GowinConfigCtx);
    fn gowin_jtag_init() -> u32;
    fn gowin_jtag_deinit();
    fn gowin_jtag_get_idcode() -> u32;
    fn gowin_jtag_read_usercode() -> u32;
    fn gowin_jtag_read_status() -> u32;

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
    fn fpga_hf_set_pwm(duty: u16) -> i32;
    fn fpga_hf_target_start() -> i32;
    fn fpga_hf_target_read(value: *mut u8, clock: *mut u32) -> i32;
    fn fpga_hf_target_clock() -> u32;
    fn fpga_hf_target_send_at(start_clock: u32, tx: *const u8, tx_len: u16) -> i32;
    fn fpga_hf_target_stop();
    fn fpga_ssc_test(
        mode: u8,
        captured: *mut u16,
        remaining: *mut u16,
        sample: *mut u8,
        sample_len: u16,
    ) -> i32;
}

/// Configures the 24 MHz clock output on PA8 (PLL / 3 / 4).
fn fpga_24mhz_init() {
    unsafe {
        spl_gpio_clock_enable(GPIO_A);
        /* Match the vendor order: select the mux, then set the pin mode. */
        spl_gpio_mux(GPIO_A, 8, 0);
        spl_gpio_mux_init(GPIO_A, PA8, GPIO_PULL_NONE);
        crm_clkout_div_set(0, 5, 9);
        crm_clock_out1_set(3);
    }
}

/// Restores the JTAG pin directions after the SSC command SPI shared them.
fn fpga_jtag_gpio_init() {
    unsafe {
        spl_gpio_clock_enable(GPIO_A);
        spl_gpio_clock_enable(GPIO_C);
        spl_gpio_clock_enable(GPIO_D);

        spl_gpio_output_init(GPIO_C, PC10, 0, GPIO_PULL_DOWN); /* TCK */
        spl_gpio_output_init(GPIO_A, PA15, 0, GPIO_PULL_UP); /* TMS */
        spl_gpio_output_init(GPIO_C, PC12, 0, GPIO_PULL_UP); /* TDI */
        spl_gpio_output_init(GPIO_D, PD2, 0, GPIO_PULL_UP); /* JTAGSEL */
        spl_gpio_input_init(GPIO_C, PC11, GPIO_PULL_NONE); /* TDO */
    }
}

/// Loads the bitstream into the FPGA SRAM if it is not loaded yet.
pub fn load() -> bool {
    if FPGA_LOADED.load(Ordering::Relaxed) {
        return true;
    }

    fpga_24mhz_init();
    fpga_jtag_gpio_init();

    let mut ctx = GowinConfigCtx {
        x_page_buf: [0; 256],
        tx_pos: 0,
        tx_total: BITSTREAM.len() as u32,
        is_cfg_sram: true,
        status: 0,
    };

    unsafe {
        gowin_jtag_start_config(&mut ctx);
        if ctx.status != GOWIN_JTAG_OK {
            return false;
        }

        gowin_jtag_config_write(
            BITSTREAM.as_ptr() as *mut u8,
            BITSTREAM.len() as u32,
            &mut ctx,
        );
        if ctx.status != GOWIN_JTAG_OK {
            return false;
        }

        gowin_jtag_stop_config(&mut ctx);
        if ctx.status != GOWIN_JTAG_OK {
            return false;
        }
    }

    FPGA_LOADED.store(true, Ordering::Relaxed);
    true
}

/// C entry point used by the SSC shim.
#[unsafe(no_mangle)]
pub extern "C" fn fpga_load() -> i32 {
    if load() { 0 } else { -1 }
}

/// Reads the Gowin IDCODE, USERCODE, and status register.
pub fn info() -> Option<(u32, u32, u32)> {
    if !load() {
        return None;
    }

    fpga_jtag_gpio_init();
    if unsafe { gowin_jtag_init() } != GOWIN_JTAG_OK {
        return None;
    }

    let idcode = unsafe { gowin_jtag_get_idcode() };
    let usercode = unsafe { gowin_jtag_read_usercode() };
    let status = unsafe { gowin_jtag_read_status() };
    unsafe { gowin_jtag_deinit() };

    Some((idcode, usercode, status))
}

/// Configures the FPGA switch, SSC pins, and command SPI pins.
///
/// The C shim calls this after loading the bitstream, because the Gowin JTAG
/// loader shares the command-pin pins.
#[unsafe(no_mangle)]
pub extern "C" fn board_fpga_pins_init() {
    const FPGA_SWITCH: u32 = 1 << 5;
    const SSC_FRAME: u32 = 1 << 6;
    const SSC_CLK: u32 = 1 << 7;
    const SSC_DOUT: u32 = 1 << 8;
    const SSC_DIN: u32 = 1 << 9;
    const CMD_SCK: u32 = 1 << 10;
    const CMD_MISO: u32 = 1 << 11;
    const CMD_MOSI: u32 = 1 << 12;
    const CMD_CS: u32 = 1 << 15;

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

/// Layout of `spi_init_type` from `at32f435_437_spi.h`, in field order.
///
/// arm-none-eabi-gcc uses short enums, so every field of the vendor struct is
/// one byte and the whole struct is 8 bytes, not eight 32-bit enums.
#[repr(C)]
struct SpiInitType {
    transmission_mode: u8,
    master_slave_mode: u8,
    mclk_freq_division: u8,
    first_bit_transmission: u8,
    frame_bit_num: u8,
    clock_polarity: u8,
    clock_phase: u8,
    cs_mode_selection: u8,
}

const _: () = assert!(core::mem::size_of::<SpiInitType>() == 8);
const _: () = assert!(core::mem::align_of::<SpiInitType>() == 1);

unsafe extern "C" {
    fn spi_i2s_reset(spi: *mut c_void);
    fn spi_init(spi: *mut c_void, init: *mut SpiInitType);
    fn spi_ti_mode_enable(spi: *mut c_void, state: u32);
    fn spi_i2s_dma_receiver_enable(spi: *mut c_void, state: u32);
    fn spi_enable(spi: *mut c_void, state: u32);
}

/// Configures the SPI3 command master and the SPI4 SSC slave.
///
/// `width` is the SSC word width in bytes: 2 selects 16-bit frames, anything
/// else selects 8-bit frames. The C shim calls this after
/// [`board_fpga_pins_init`].
#[unsafe(no_mangle)]
pub extern "C" fn board_fpga_spi_init(width: u8) {
    /* SPI3_BASE = APB1PERIPH_BASE + 0x3C00 and SPI4_BASE = APB2PERIPH_BASE +
     * 0x3400 in at32f435_437.h. The CRM values are MAKE_VALUE(offset, bit)
     * in at32f435_437_crm.h: SPI3 = MAKE_VALUE(0x40, 15), SPI4 =
     * MAKE_VALUE(0x44, 13). */
    const SPI3_BASE: usize = 0x4000_3C00;
    const SPI4_BASE: usize = 0x4001_3400;
    const CRM_SPI3_PERIPH_CLOCK: u32 = 0x0040_000F;
    const CRM_SPI4_PERIPH_CLOCK: u32 = 0x0044_000D;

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
    const SPL_TRUE: u32 = 1;

    unsafe {
        /* Command SPI: SPI3 master, full duplex, MCLK / 4, MSB first, 16-bit
         * words, software CS. The C shim drives CS itself. */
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

/// Sets the PM5 BOOST PWM low-count (12 bits).
pub fn hf_set_pwm(duty: u16) -> bool {
    unsafe { fpga_hf_set_pwm(duty) == 0 }
}

/// Starts ISO18092 target listen mode without driving our own field.
pub fn target_start() -> bool {
    unsafe { fpga_hf_target_start() == 0 }
}

/// Reads one demodulated SSC byte and its TMR2 clock.
pub fn target_read() -> Option<(u8, u32)> {
    let mut value = 0u8;
    let mut clock = 0u32;
    let rc = unsafe { fpga_hf_target_read(&mut value, &mut clock) };
    if rc > 0 { Some((value, clock)) } else { None }
}

/// Returns the current TMR2 clock in SSC bit ticks.
pub fn target_clock() -> u32 {
    unsafe { fpga_hf_target_clock() }
}

/// Waits until `start_clock` and sends the target response by load modulation.
pub fn target_send_at(start_clock: u32, tx: &[u8]) -> bool {
    if tx.is_empty() || tx.len() > u16::MAX as usize {
        return false;
    }
    unsafe { fpga_hf_target_send_at(start_clock, tx.as_ptr(), tx.len() as u16) == 0 }
}

/// Stops target mode and turns the FPGA off.
pub fn target_stop() {
    unsafe { fpga_hf_target_stop() }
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
