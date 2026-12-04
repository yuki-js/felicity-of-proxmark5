//! The felicity-pm5 application loop.

use pm5_platform_api::{Led, Platform};
use pm5_protocol::Decoder;

use crate::commands::{self, Link};
use crate::felica::Emulator;

/// The felicity-pm5 application.
pub struct FelicityApp {
    usb_decoder: Decoder,
    bwm_decoder: Decoder,
    emulator: Emulator,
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
            emulator: Emulator::new(),
            output: [0; 256],
            raw: [0; 16384],
            last_connected: false,
        }
    }
}

impl FelicityApp {
    /// Runs the application against the platform capabilities.
    ///
    /// The target listens from boot. Each iteration gives the target most of
    /// the loop period and then services the host links, so a host command
    /// still runs while the card answers a reader.
    pub fn run<P: Platform>(&mut self, services: &mut P) -> ! {
        services.all_off();
        let _ = self.emulator.start(services);

        loop {
            services.poll();

            if !self.emulator.active() {
                let _ = self.emulator.start(services);
            }
            self.emulator.run_for(services, 10);

            let connected = services.connected();
            if connected != self.last_connected {
                services.set(Led::A, connected);
                self.last_connected = connected;
            }

            let mut buf = [0u8; 64];

            let n = services.read(&mut buf);
            if n > 0 {
                let decoder = &mut self.usb_decoder;
                let emulator = &mut self.emulator;
                let output = &mut self.output;
                let raw = &mut self.raw;
                decoder.feed(&buf[..n], |frame| {
                    commands::handle(emulator, services, Link::Usb, output, raw, &frame)
                });
            }

            let n = services.bwm_read(&mut buf);
            if n > 0 {
                let decoder = &mut self.bwm_decoder;
                let emulator = &mut self.emulator;
                let output = &mut self.output;
                let raw = &mut self.raw;
                decoder.feed(&buf[..n], |frame| {
                    commands::handle(emulator, services, Link::Bwm, output, raw, &frame)
                });
            }

            /* The target already held the loop for a full period. Do not add
             * a delay here: the FPGA receive buffer is small, and a gap long
             * enough for a Polling request loses its bytes. */
        }
    }
}

impl Default for FelicityApp {
    fn default() -> Self {
        Self::new()
    }
}
