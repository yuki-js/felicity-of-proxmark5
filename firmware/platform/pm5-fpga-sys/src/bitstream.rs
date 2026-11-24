//! FPGA bitstream loading: the 24 MHz clock output, the Gowin JTAG pin
//! directions, and the load sequence.

use at32_spl_sys::{
    GPIO_A, GPIO_C, GPIO_D, GPIO_PULL_DOWN, GPIO_PULL_NONE, GPIO_PULL_UP, crm_clkout_div_set,
    crm_clock_out1_set, spl_gpio_clock_enable, spl_gpio_input_init, spl_gpio_mux,
    spl_gpio_mux_init, spl_gpio_output_init,
};
use core::sync::atomic::{AtomicBool, Ordering};

use crate::board::CMD_CS;

/// PM5 FPGA bitstream (Gowin GW1NR-9, from the pinned upstream resource).
pub static BITSTREAM: &[u8] = include_bytes!("../bitstream/fpga_pm5.bin");

const GOWIN_JTAG_OK: u32 = 0;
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
        spl_gpio_output_init(GPIO_A, CMD_CS, 0, GPIO_PULL_UP); /* TMS */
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

/// C entry point for the FPGA loader.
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
