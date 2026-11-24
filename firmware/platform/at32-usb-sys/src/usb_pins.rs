//! OTG2 (USB device) pin setup for the PM5 board.
//!
//! `usb_conf.h` selects `OTG_USB_ID 2`, so the USB device pins are PB14 (DM)
//! and PB15 (DP), muxed onto AF12. The GPIO clock, mode, and mux are board
//! wiring; the USB clock and OTG core stay in the C shim.
//!
//! The initialisation function only builds for the bare-metal target. The SPL
//! functions it calls are linked by the final firmware image (`at32-spl-sys`);
//! a host build of this crate has no such symbols. The constants and the struct
//! layout are compiled on every target so the host tests can check them.

/* Vendor macros, copied from `at32f435_437_gpio.h`, `at32f435_437_crm.h`,
 * `at32f435_437.h`, and `vendor/at32_usb/usb_conf.h`. */
const GPIOB_BASE: usize = 0x4002_0400;
const CRM_GPIOB_PERIPH_CLOCK: u32 = (0x30 << 16) | 1;
const GPIO_PINS_14: u32 = 0x4000;
const GPIO_PINS_15: u32 = 0x8000;
const GPIO_PINS_SOURCE14: u32 = 0x0e;
const GPIO_PINS_SOURCE15: u32 = 0x0f;
const GPIO_MUX_12: u32 = 0x0c;
/* The four enum fields are one byte each: arm-none-eabi-gcc defaults to
 * -fshort-enums, so `gpio_init_type` is 8 bytes, not 20. */
const GPIO_MODE_MUX: u8 = 0x02;
const GPIO_OUTPUT_PUSH_PULL: u8 = 0x00;
const GPIO_PULL_NONE: u8 = 0x00;
const GPIO_DRIVE_STRENGTH_STRONGER: u8 = 0x01;
const TRUE: u32 = 1;

/// Opaque `gpio_type *`. Only the vendor SPL dereferences it.
#[repr(C)]
struct GpioType {
    _private: [u8; 0],
}

/// Mirrors `gpio_init_type` from `at32f435_437_gpio.h`: `gpio_pins` first,
/// then the four enum fields. The vendor build uses short enums, so each enum
/// field is one byte and the whole struct is 8 bytes.
#[repr(C)]
struct GpioInitType {
    /// Pin mask from `GPIO_PINS_n`.
    gpio_pins: u32,
    /// `gpio_output_type`.
    gpio_out_type: u8,
    /// `gpio_pull_type`.
    gpio_pull: u8,
    /// `gpio_mode_type`.
    gpio_mode: u8,
    /// `gpio_drive_type`.
    gpio_drive_strength: u8,
}

const _: () = assert!(core::mem::size_of::<GpioInitType>() == 8);
const _: () = assert!(core::mem::align_of::<GpioInitType>() == 4);
const _: () = assert!(core::mem::offset_of!(GpioInitType, gpio_out_type) == 4);
const _: () = assert!(core::mem::offset_of!(GpioInitType, gpio_pull) == 5);
const _: () = assert!(core::mem::offset_of!(GpioInitType, gpio_mode) == 6);
const _: () = assert!(core::mem::offset_of!(GpioInitType, gpio_drive_strength) == 7);

#[cfg(target_os = "none")]
unsafe extern "C" {
    /// `void crm_periph_clock_enable(crm_periph_clock_type, confirm_state)`.
    fn crm_periph_clock_enable(value: u32, state: u32);
    /// `void gpio_default_para_init(gpio_init_type *)`.
    fn gpio_default_para_init(init: *mut GpioInitType);
    /// `void gpio_init(gpio_type *, gpio_init_type *)`.
    fn gpio_init(gpio: *mut GpioType, init: *const GpioInitType);
    /// `void gpio_pin_mux_config(gpio_type *, gpio_pins_source_type,
    /// gpio_mux_sel_type)`.
    fn gpio_pin_mux_config(gpio: *mut GpioType, source: u32, mux: u32);
}

/// Initialises PB14/PB15 as OTG2 DM/DP in mux mode.
///
/// The C shim calls this from `usb_cdc_init()` before it enables the OTG
/// clock.
#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub extern "C" fn board_usb_pins_init() {
    let gpio = GPIOB_BASE as *mut GpioType;
    let mut init = GpioInitType {
        gpio_pins: 0,
        gpio_out_type: 0,
        gpio_pull: 0,
        gpio_mode: 0,
        gpio_drive_strength: 0,
    };

    unsafe {
        crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, TRUE);

        gpio_default_para_init(&mut init);
        init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
        init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
        init.gpio_mode = GPIO_MODE_MUX;
        init.gpio_pull = GPIO_PULL_NONE;
        init.gpio_pins = GPIO_PINS_15 | GPIO_PINS_14;
        gpio_init(gpio, &init);

        gpio_pin_mux_config(gpio, GPIO_PINS_SOURCE15, GPIO_MUX_12);
        gpio_pin_mux_config(gpio, GPIO_PINS_SOURCE14, GPIO_MUX_12);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::size_of;

    #[test]
    fn init_struct_matches_the_vendor_layout() {
        /* One 32-bit pin mask, then four one-byte short enums. */
        assert_eq!(size_of::<GpioInitType>(), 8);
        assert_eq!(core::mem::offset_of!(GpioInitType, gpio_out_type), 4);
        assert_eq!(core::mem::offset_of!(GpioInitType, gpio_pull), 5);
        assert_eq!(core::mem::offset_of!(GpioInitType, gpio_mode), 6);
        assert_eq!(core::mem::offset_of!(GpioInitType, gpio_drive_strength), 7);
        /* gpio_type is opaque: the vendor SPL owns the register layout. */
        assert_eq!(size_of::<GpioType>(), 0);
    }

    #[test]
    fn pin_constants_match_the_vendor_headers() {
        assert_eq!(GPIOB_BASE, 0x4002_0400);
        assert_eq!(CRM_GPIOB_PERIPH_CLOCK, 0x0030_0001);
        assert_eq!(GPIO_PINS_14, 1 << 14);
        assert_eq!(GPIO_PINS_15, 1 << 15);
        assert_eq!(GPIO_PINS_SOURCE14, 14);
        assert_eq!(GPIO_PINS_SOURCE15, 15);
        assert_eq!(GPIO_MUX_12, 12);
        assert_eq!(GPIO_MODE_MUX, 0x02);
        assert_eq!(GPIO_OUTPUT_PUSH_PULL, 0x00);
        assert_eq!(GPIO_PULL_NONE, 0x00);
        assert_eq!(GPIO_DRIVE_STRENGTH_STRONGER, 0x01);
        assert_eq!(TRUE, 1);
    }

    #[test]
    fn init_values_select_mux_mode_on_both_data_pins() {
        let init = GpioInitType {
            gpio_pins: GPIO_PINS_15 | GPIO_PINS_14,
            gpio_out_type: GPIO_OUTPUT_PUSH_PULL,
            gpio_pull: GPIO_PULL_NONE,
            gpio_mode: GPIO_MODE_MUX,
            gpio_drive_strength: GPIO_DRIVE_STRENGTH_STRONGER,
        };

        assert_eq!(init.gpio_pins, 0xc000);
        assert_eq!(init.gpio_out_type, 0);
        assert_eq!(init.gpio_pull, 0);
        assert_eq!(init.gpio_mode, 2);
        assert_eq!(init.gpio_drive_strength, 1);
    }
}
