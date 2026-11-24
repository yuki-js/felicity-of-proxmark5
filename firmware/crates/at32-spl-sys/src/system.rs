//! Power, flash, and system-clock helpers.

unsafe extern "C" {
    /// Sets the PWC LDO output to 1.3 V.
    pub fn spl_pwc_ldo_1v3();

    /// Sets the flash clock divider to 3.
    pub fn spl_flash_div_3();

    /// Returns the current system core clock.
    pub fn spl_system_core_clock() -> u32;

    /// Recomputes the system core clock.
    pub fn system_core_clock_update();

    /// Enables or disables continuous flash read.
    pub fn flash_continue_read_enable(state: u32);
}
