#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;

// The BSP and command dispatch are wired in the next step. This reference
// keeps the dependency real until then.
const _: u8 = pm5_core::felica::POLL_RESPONSE;

#[entry]
fn main() -> ! {
    loop {
        cortex_m::asm::wfi();
    }
}
