#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use pm5_hal::{Clock, Led};
use pm5_system::System;

#[entry]
fn main() -> ! {
    let mut system = System::init();

    loop {
        system.set(true);
        system.delay_ms(200);
        system.set(false);
        system.delay_ms(800);
    }
}
