#![no_std]
//! PM5 system layer: board, clock, power, and later USB and FPGA.
//!
//! `unsafe` and the C ABI stay here. Userland code uses [`pm5_hal`] traits.

use pm5_hal::{Clock, Led, Reboot};

/// The PM5 board.
pub struct System;

impl System {
    /// Initialises the power latch, the 288 MHz clock, and the LEDs.
    pub fn init() -> Self {
        unsafe {
            at32_spl_sys::board_init();
        }
        Self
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
