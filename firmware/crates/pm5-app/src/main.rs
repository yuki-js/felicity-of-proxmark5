#![no_std]
#![no_main]

use at32f4xx_pac as _;
use cortex_m::interrupt;
use cortex_m_rt::entry;
use panic_halt as _;
use pm5_hal::{Button, Clock, Led, Reboot, Usb};
use pm5_protocol::{dispatch, Decoder, Dispatch};
use pm5_system::System;

#[entry]
fn main() -> ! {
    unsafe {
        interrupt::enable();
    }

    let mut system = System::init_board();
    let mut held_ms = 0u32;

    /* Three-second boot window. The LED blinks fast; hold the board button
     * for one second to return to the bootrom before USB is initialised. */
    for _ in 0..150 {
        system.set(true);
        system.delay_ms(10);
        system.set(false);
        system.delay_ms(10);
        if system.pressed() {
            held_ms += 20;
            if held_ms >= 1000 {
                system.reboot_to_bootloader();
            }
        } else {
            held_ms = 0;
        }
    }

    system.init_usb();

    if !system.usb_ready() {
        /* Blink the usbd_init status once: 1 blink means 0, 2 means 1, etc.
         * Then fall through to the fast-blink loop and the button escape. */
        let blinks = (system.usb_status().clamp(0, 8) + 1) as u32;
        for _ in 0..blinks {
            system.set(true);
            system.delay_ms(200);
            system.set(false);
            system.delay_ms(200);
        }
        system.delay_ms(1000);
    }

    let mut decoder = Decoder::new();
    let mut output = [0u8; 256];
    held_ms = 0;
    let mut blink = false;
    let mut last_connected = false;

    loop {
        let usb_ready = system.usb_ready();

        if usb_ready {
            let connected = system.connected();
            if connected != last_connected {
                system.set(connected);
                last_connected = connected;
            }

            let mut buf = [0u8; 64];
            let n = system.read(&mut buf);
            if n > 0 {
                decoder.feed(&buf[..n], |frame| match dispatch(&frame) {
                    Dispatch::Reply(response) => {
                        if let Ok(len) = response.encode(&mut output) {
                            let _ = system.write(&output[..len]);
                        }
                    }
                    Dispatch::ReplyThenReboot(response) => {
                        if let Ok(len) = response.encode(&mut output) {
                            let _ = system.write(&output[..len]);
                        }
                        system.reboot_to_bootloader();
                    }
                    Dispatch::Ignore => {}
                });
            }
        } else {
            system.set(blink);
            blink = !blink;
        }

        let step_ms = if usb_ready { 10 } else { 100 };
        if system.pressed() {
            held_ms += step_ms;
            if held_ms >= 2000 {
                system.reboot_to_bootloader();
            }
        } else {
            held_ms = 0;
        }

        system.delay_ms(step_ms);
    }
}
