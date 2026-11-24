//! GPIO pins, pull selection, and the SPL wrappers from
//! `at32f435_437_gpio.h` that `shim/spl_glue.c` implements.

/// GPIO port identifiers used by the `spl_gpio_*` functions.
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
}
