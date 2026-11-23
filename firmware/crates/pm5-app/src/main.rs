#![no_std]
#![no_main]

use pm5_hal::{Clock, Led, Leds, Reboot, Usb};
use pm5_protocol::{Decoder, Dispatch, dispatch};
use pm5_system::{Application, Services};

struct FelicityApp {
    decoder: Decoder,
    output: [u8; 256],
    last_connected: bool,
}

impl FelicityApp {
    fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            output: [0; 256],
            last_connected: false,
        }
    }
}

impl Application for FelicityApp {
    fn run(&mut self, services: &mut Services) -> ! {
        services.all_off();

        loop {
            services.poll();

            let connected = services.connected();
            if connected != self.last_connected {
                services.set(Led::A, connected);
                self.last_connected = connected;
            }

            let mut buf = [0u8; 64];
            let n = services.read(&mut buf);
            if n > 0 {
                let output = &mut self.output;
                self.decoder
                    .feed(&buf[..n], |frame| match dispatch(&frame) {
                        Dispatch::Reply(response) => {
                            if let Ok(len) = response.encode(output) {
                                let _ = services.write(&output[..len]);
                            }
                        }
                        Dispatch::ReplyThenReboot(response) => {
                            if let Ok(len) = response.encode(output) {
                                let _ = services.write(&output[..len]);
                            }
                            services.reboot_to_bootloader();
                        }
                        Dispatch::Ignore => {}
                    });
            }

            services.delay_ms(10);
        }
    }
}

pm5_system::entry!(FelicityApp::new());
