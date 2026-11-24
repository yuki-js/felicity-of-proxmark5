#![no_std]
//! Raw C ABI for the AT32 SPL and the thin SPL glue.
//!
//! This crate contains vendor SPL functions and small wrappers for SPL
//! macros, static inline helpers, and bitfields. Board sequencing, clock
//! policy, and protocol logic live in Rust.

/// GPIO port identifiers used by [`spl_gpio_*`].
pub const GPIO_A: u8 = 0;
/// GPIO port B.
pub const GPIO_B: u8 = 1;
/// GPIO port C.
pub const GPIO_C: u8 = 2;
/// GPIO port D.
pub const GPIO_D: u8 = 3;

/// GPIO pull selection: none.
pub const GPIO_PULL_NONE: u8 = 0;
/// GPIO pull selection: up.
pub const GPIO_PULL_UP: u8 = 1;
/// GPIO pull selection: down.
pub const GPIO_PULL_DOWN: u8 = 2;

unsafe extern "C" {
    /// Enables the peripheral clock for one GPIO port.
    pub fn spl_gpio_clock_enable(port: u8);

    /// Drives the selected pins high.
    pub fn spl_gpio_set(port: u8, pins: u32);

    /// Drives the selected pins low.
    pub fn spl_gpio_reset(port: u8, pins: u32);

    /// Reads the input data register.
    pub fn spl_gpio_read(port: u8) -> u32;

    /// Initialises pins as push-pull or open-drain outputs.
    pub fn spl_gpio_output_init(port: u8, pins: u32, open_drain: u8, pull: u8);

    /// Initialises pins as inputs.
    pub fn spl_gpio_input_init(port: u8, pins: u32, pull: u8);

    /// Initialises pins in mux mode.
    pub fn spl_gpio_mux_init(port: u8, pins: u32, pull: u8);

    /// Configures the pin mux for one pin source.
    pub fn spl_gpio_mux(port: u8, source: u8, mux: u8);

    /// Sets the PWC LDO output to 1.3 V.
    pub fn spl_pwc_ldo_1v3();

    /// Sets the flash clock divider to 3.
    pub fn spl_flash_div_3();

    /// Returns the current system core clock.
    pub fn spl_system_core_clock() -> u32;

    /// Resets the CRM registers.
    pub fn crm_reset();

    /// Enables one peripheral clock.
    pub fn crm_periph_clock_enable(value: u32, state: u32);

    /// Enables or disables one clock source.
    pub fn crm_clock_source_enable(source: u32, state: u32);

    /// Waits for the HEXT oscillator. Returns 0 while unstable.
    pub fn crm_hext_stable_wait() -> u32;

    /// Configures the PLL.
    pub fn crm_pll_config(source: u32, pll_ns: u16, pll_ms: u16, pll_fr: u32);

    /// Returns one CRM flag.
    pub fn crm_flag_get(flag: u32) -> u32;

    /// Sets the AHB divider.
    pub fn crm_ahb_div_set(value: u32);

    /// Sets the APB1 divider.
    pub fn crm_apb1_div_set(value: u32);

    /// Sets the APB2 divider.
    pub fn crm_apb2_div_set(value: u32);

    /// Enables or disables automatic step mode.
    pub fn crm_auto_step_mode_enable(state: u32);

    /// Switches the system clock.
    pub fn crm_sysclk_switch(value: u32);

    /// Returns the current system clock source.
    pub fn crm_sysclk_switch_status_get() -> u32;

    /// Configures the CLKOUT divider.
    pub fn crm_clkout_div_set(index: u32, div1: u32, div2: u32);

    /// Selects the CLKOUT1 source.
    pub fn crm_clock_out1_set(clkout: u32);

    /// Recomputes the system core clock.
    pub fn system_core_clock_update();

    /// Enables or disables continuous flash read.
    pub fn flash_continue_read_enable(state: u32);
}
