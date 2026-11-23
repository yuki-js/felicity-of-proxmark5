#![no_std]
//! PM5 system layer: board, clock, power, and USB CDC.
//!
//! `unsafe` and the C ABI stay here. Userland code uses [`pm5_hal`] traits.

use pm5_hal::{Button, Clock, Led, Reboot, Usb};

/// The PM5 board.
pub struct System {
    usb_ok: bool,
}

impl System {
    /// Initialises the power latch, the 288 MHz clock, the LEDs, and the
    /// button. USB is deliberately not initialised here, so the caller can
    /// offer a bootrom window before the USB stack runs.
    pub fn init_board() -> Self {
        unsafe {
            at32_spl_sys::board_init();
        }
        Self { usb_ok: false }
    }

    /// Initialises the USB CDC device.
    pub fn init_usb(&mut self) {
        self.usb_ok = unsafe { at32_usb_sys::usb_cdc_init() == 0 };
    }

    /// True when the USB device initialised successfully.
    pub fn usb_ready(&self) -> bool {
        self.usb_ok
    }

    /// Last USB initialisation status. Zero is success.
    pub fn usb_status(&self) -> i32 {
        unsafe { at32_usb_sys::usb_cdc_status_get() }
    }
}

impl Led for System {
    fn set(&mut self, on: bool) {
        unsafe {
            at32_spl_sys::board_led_a(on as i32);
        }
    }
}

impl Clock for System {
    fn delay_ms(&mut self, ms: u32) {
        unsafe {
            at32_spl_sys::board_delay_ms(ms);
        }
    }
}

impl Reboot for System {
    fn reboot_to_bootloader(&mut self) -> ! {
        unsafe { at32_spl_sys::board_reboot_to_bootloader() }
    }
}

impl Button for System {
    fn pressed(&mut self) -> bool {
        unsafe { at32_spl_sys::board_button_pressed() != 0 }
    }
}

impl Usb for System {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        if buf.is_empty() || buf.len() > u16::MAX as usize {
            return 0;
        }
        let n = unsafe { at32_usb_sys::usb_cdc_read(buf.as_mut_ptr(), buf.len() as u16) };
        if n > 0 {
            (n as usize).min(buf.len())
        } else {
            0
        }
    }

    fn write(&mut self, data: &[u8]) -> bool {
        if data.len() > u16::MAX as usize {
            return false;
        }
        unsafe { at32_usb_sys::usb_cdc_write(data.as_ptr(), data.len() as u16) == 0 }
    }

    fn connected(&mut self) -> bool {
        unsafe { at32_usb_sys::usb_cdc_connected() != 0 }
    }
}
