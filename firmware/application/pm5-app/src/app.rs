//! The felicity-pm5 application loop.

use pm5_platform_api::{Led, Platform};
use pm5_protocol::Decoder;

use crate::commands::{self, Link};

/// The felicity-pm5 application.
pub struct FelicityApp {
    usb_decoder: Decoder,
    bwm_decoder: Decoder,
    output: [u8; 1024],
    raw: [u8; 16384],
    last_connected: bool,
    profile: pm5_felica::CardProfile,
    profile_rx_total: usize,
    profile_rx_filled: usize,
}

impl FelicityApp {
    /// Creates the application state.
    pub fn new() -> Self {
        Self {
            usb_decoder: Decoder::new(),
            bwm_decoder: Decoder::new(),
            output: [0; 1024],
            raw: [0; 16384],
            last_connected: false,
            profile: crate::default_profile::student_card(),
            profile_rx_total: 0,
            profile_rx_filled: 0,
        }
    }
}

impl FelicityApp {
    /// Runs the application against the platform capabilities.
    pub fn run<P: Platform>(&mut self, services: &mut P) -> ! {
        services.all_off();
        if let Some(profile) = crate::profile::load(services, &mut self.raw) {
            self.profile = profile;
        } else {
            self.profile = crate::default_profile::student_card();
        }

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
                let profile = &mut self.profile;
                let profile_rx_total = &mut self.profile_rx_total;
                let profile_rx_filled = &mut self.profile_rx_filled;
                self.usb_decoder.feed(&buf[..n], |frame| {
                    commands::handle(
                        services,
                        Link::Usb,
                        output,
                        raw,
                        profile,
                        profile_rx_total,
                        profile_rx_filled,
                        &frame,
                    )
                });
            }

            let n = services.bwm_read(&mut buf);
            if n > 0 {
                let output = &mut self.output;
                let raw = &mut self.raw;
                let profile = &mut self.profile;
                let profile_rx_total = &mut self.profile_rx_total;
                let profile_rx_filled = &mut self.profile_rx_filled;
                self.bwm_decoder.feed(&buf[..n], |frame| {
                    commands::handle(
                        services,
                        Link::Bwm,
                        output,
                        raw,
                        profile,
                        profile_rx_total,
                        profile_rx_filled,
                        &frame,
                    )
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
