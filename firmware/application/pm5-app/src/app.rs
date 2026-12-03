//! The felicity-pm5 application loop.

use pm5_platform_api::{Led, Platform};
use pm5_protocol::Decoder;

use crate::commands::{self, Link};

/// The felicity-pm5 application.
pub struct FelicityApp {
    usb_decoder: Decoder,
    bwm_decoder: Decoder,
    output: [u8; 256],
    raw: [u8; 16384],
    last_connected: bool,
}

impl FelicityApp {
    /// Creates the application state.
    pub fn new() -> Self {
        Self {
            usb_decoder: Decoder::new(),
            bwm_decoder: Decoder::new(),
            output: [0; 256],
            raw: [0; 16384],
            last_connected: false,
        }
    }
}

impl FelicityApp {
    /// Runs the application against the platform capabilities.
    pub fn run<P: Platform>(&mut self, services: &mut P) -> ! {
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
                let raw = &mut self.raw;
                self.usb_decoder.feed(&buf[..n], |frame| {
                    commands::handle(services, Link::Usb, output, raw, &frame)
                });
            }

            let n = services.bwm_read(&mut buf);
            if n > 0 {
                let output = &mut self.output;
                let raw = &mut self.raw;
                self.bwm_decoder.feed(&buf[..n], |frame| {
                    commands::handle(services, Link::Bwm, output, raw, &frame)
                });
            }

            services.delay_ms(10);
        }
    }
}

impl Default for FelicityApp {
    fn default() -> Self {
        Self::new()
    }
}
