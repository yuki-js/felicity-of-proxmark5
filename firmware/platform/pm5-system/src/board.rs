//! PM5 board sequencing.
//!
//! The hardware access goes through the thin SPL glue. The power latch, clock
//! tree, LED, button, delay, and bootrom policy live here in Rust.

use at32_spl_sys::{
    GPIO_B, GPIO_C, GPIO_PULL_DOWN, GPIO_PULL_NONE, crm_ahb_div_set, crm_apb1_div_set,
    crm_apb2_div_set, crm_auto_step_mode_enable, crm_clock_source_enable, crm_flag_get,
    crm_hext_stable_wait, crm_periph_clock_enable, crm_pll_config, crm_reset, crm_sysclk_switch,
    crm_sysclk_switch_status_get, flash_continue_read_enable, spl_flash_div_3,
    spl_gpio_clock_enable, spl_gpio_input_init, spl_gpio_output_init, spl_gpio_read,
    spl_gpio_reset, spl_gpio_set, spl_pwc_ldo_1v3, spl_system_core_clock, system_core_clock_update,
};
use cortex_m::peripheral::{SCB, SYST};
use pm5_platform_api::Led;

const POWER_PORT: u8 = GPIO_B;
const POWER_PIN: u32 = 1 << 0;

const LED_PORT: u8 = GPIO_C;
const LED_A: u32 = 1 << 3;
const LED_B: u32 = 1 << 15;
const LED_C: u32 = 1 << 14;
const LED_D: u32 = 1 << 13;
const LED_ALL: u32 = LED_A | LED_B | LED_C | LED_D;

const BUTTON_PORT: u8 = GPIO_B;
const BUTTON_PIN: u32 = 1 << 12;

const CRM_PWC_PERIPH_CLOCK: u32 = (0x40 << 16) | 28;
const CRM_PLL_STABLE_FLAG: u32 = 25;
const CRM_PLL_SOURCE_HEXT: u32 = 0x01;
const CRM_PLL_FR_4: u32 = 0x02;
const CRM_CLOCK_SOURCE_HEXT: u32 = 0x01;
const CRM_CLOCK_SOURCE_PLL: u32 = 0x02;
const CRM_AHB_DIV_1: u32 = 0x00;
const CRM_APB1_DIV_2: u32 = 0x04;
const CRM_APB2_DIV_2: u32 = 0x04;
const CRM_SCLK_PLL: u32 = 0x02;
const TRUE: u32 = 1;
const SET: u32 = 1;

/// Initialises the power latch, clock tree, LEDs, and button.
pub fn init() {
    power_latch_init();
    clock_init();
    leds_init();
    button_init();
}

fn power_latch_init() {
    unsafe {
        spl_gpio_clock_enable(POWER_PORT);
        /* Set the output data before switching to output, so PB0 never
         * glitches low and releases the power latch. */
        spl_gpio_set(POWER_PORT, POWER_PIN);
        spl_gpio_output_init(POWER_PORT, POWER_PIN, 0, GPIO_PULL_NONE);
    }
}

fn clock_init() {
    unsafe {
        crm_reset();

        crm_periph_clock_enable(CRM_PWC_PERIPH_CLOCK, TRUE);
        spl_pwc_ldo_1v3();
        spl_flash_div_3();

        crm_clock_source_enable(CRM_CLOCK_SOURCE_HEXT, TRUE);
        while crm_hext_stable_wait() == 0 {}

        crm_pll_config(CRM_PLL_SOURCE_HEXT, 144, 1, CRM_PLL_FR_4);
        crm_clock_source_enable(CRM_CLOCK_SOURCE_PLL, TRUE);
        while crm_flag_get(CRM_PLL_STABLE_FLAG) != SET {}

        crm_ahb_div_set(CRM_AHB_DIV_1);
        crm_apb2_div_set(CRM_APB2_DIV_2);
        crm_apb1_div_set(CRM_APB1_DIV_2);

        crm_auto_step_mode_enable(TRUE);
        crm_sysclk_switch(CRM_SCLK_PLL);
        while crm_sysclk_switch_status_get() != CRM_SCLK_PLL {}
        crm_auto_step_mode_enable(0);

        system_core_clock_update();
        flash_continue_read_enable(TRUE);
    }
}

fn leds_init() {
    unsafe {
        spl_gpio_clock_enable(LED_PORT);
        spl_gpio_set(LED_PORT, LED_ALL);
        spl_gpio_output_init(LED_PORT, LED_ALL, 1, GPIO_PULL_NONE);
    }
}

fn button_init() {
    unsafe {
        spl_gpio_clock_enable(BUTTON_PORT);
        spl_gpio_input_init(BUTTON_PORT, BUTTON_PIN, GPIO_PULL_DOWN);
    }
}

/// Drives one board LED. The LEDs are active low.
pub fn led_set(led: Led, on: bool) {
    let pin = match led {
        Led::A => LED_A,
        Led::B => LED_B,
        Led::C => LED_C,
        Led::D => LED_D,
    };
    unsafe {
        if on {
            spl_gpio_reset(LED_PORT, pin);
        } else {
            spl_gpio_set(LED_PORT, pin);
        }
    }
}

/// Turns every LED off.
pub fn leds_off() {
    unsafe {
        spl_gpio_set(LED_PORT, LED_ALL);
    }
}

/// Returns true while the board button is pressed.
pub fn button_pressed() -> bool {
    unsafe { (spl_gpio_read(BUTTON_PORT) & BUTTON_PIN) != 0 }
}

/// Busy-waits for at least `ms` milliseconds using SysTick on AHB/8.
pub fn delay_ms(ms: u32) {
    let ticks = unsafe { spl_system_core_clock() } / 8 / 1000;
    let ticks = if ticks == 0 { 1 } else { ticks };

    unsafe {
        let syst = &*SYST::PTR;
        /* AHB/8, no interrupt, counter disabled. The COUNTFLAG bit is cleared
         * by reading CSR. */
        syst.csr.write(0);
        syst.rvr.write(ticks - 1);
        syst.cvr.write(0);
        syst.csr.write(1);
        for _ in 0..ms {
            while (syst.csr.read() & (1 << 16)) == 0 {}
        }
        syst.csr.write(0);
    }
}

/// Releases the power latch and waits for the hardware to power down.
pub fn power_off() -> ! {
    leds_off();
    cortex_m::interrupt::disable();
    unsafe {
        spl_gpio_reset(POWER_PORT, POWER_PIN);
    }
    loop {
        cortex_m::asm::wfi();
    }
}

/// Writes the bootrom common area and resets into flash mode.
pub fn reboot_to_bootloader() -> ! {
    delay_ms(100);

    unsafe {
        let area = 0x2007_ffe0 as *mut u8;
        core::ptr::write_volatile(area as *mut u32, 0x4333_4d50); /* "PM3C" */
        core::ptr::write_volatile(area.add(4), 1);
        core::ptr::write_volatile(area.add(5), 1);
        cortex_m::asm::dsb();
        cortex_m::asm::isb();
    }

    SCB::sys_reset()
}

/// C entry point used by the vendor USB and Gowin shims.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn board_delay_ms(ms: u32) {
    delay_ms(ms);
}
