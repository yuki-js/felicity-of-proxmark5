//! Clock and reset control from `at32f435_437_crm.h`.

/// `CRM_GPIOA_PERIPH_CLOCK`: MAKE_VALUE(0x30, 0).
pub const CRM_GPIOA_PERIPH_CLOCK: u32 = 0x0030_0000;
/// `CRM_GPIOC_PERIPH_CLOCK`: MAKE_VALUE(0x30, 2).
pub const CRM_GPIOC_PERIPH_CLOCK: u32 = 0x0030_0002;
/// `CRM_UART4_PERIPH_CLOCK`: MAKE_VALUE(0x40, 19).
pub const CRM_UART4_PERIPH_CLOCK: u32 = 0x0040_0013;
/// `CRM_DMA1_PERIPH_CLOCK`: MAKE_VALUE(0x30, 22).
pub const CRM_DMA1_PERIPH_CLOCK: u32 = 0x0030_0016;

unsafe extern "C" {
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
}
