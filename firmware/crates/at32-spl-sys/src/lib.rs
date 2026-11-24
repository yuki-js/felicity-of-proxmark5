#![no_std]
//! Raw C ABI for the AT32 SPL board shim.
//!
//! The shim lives in `shim/board.c` and uses the vendor SPL copied under
//! `vendor/at32_sys`. Only the functions the system layer needs are exposed.

unsafe extern "C" {
    /// Latch the PM5 power supply, set the 288 MHz clock, and initialise the
    /// LEDs and button.
    pub fn board_init();

    /// Drive one LED. 0 = A, 1 = B, 2 = C, 3 = D. Active low.
    pub fn board_led_set(led: i32, on: i32);

    /// Busy-wait delay in milliseconds.
    pub fn board_delay_ms(ms: u32);

    /// Returns non-zero while the board button is pressed.
    pub fn board_button_pressed() -> i32;

    /// Reset into the PM5 bootrom flash mode. Does not return.
    pub fn board_reboot_to_bootloader() -> !;

    /// Release the PM5 power latch. Does not return.
    pub fn board_power_off() -> !;
}
