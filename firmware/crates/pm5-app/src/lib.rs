#![no_std]
//! felicity-pm5 application logic.
//!
//! This crate is a library. The board image crate (`pm5-firmware`) owns the
//! reset entry, the linker script, and the final flashable binary.

use pm5_hal::{Clock, Fpga, Iso18092, Led, Leds, Power, Reboot, Usb};
use pm5_protocol::{
    Command, Decoder, Dispatch, Frame, dispatch, encode_felica_poll, encode_fpga_info,
    encode_fpga_ssc,
};
use pm5_system::{Application, Services};

/// The felicity-pm5 application.
pub struct FelicityApp {
    decoder: Decoder,
    output: [u8; 256],
    raw: [u8; 16384],
    last_connected: bool,
}

impl FelicityApp {
    /// Creates the application state.
    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            output: [0; 256],
            raw: [0; 16384],
            last_connected: false,
        }
    }
}

fn reply(
    services: &mut Services,
    output: &mut [u8; 256],
    command: Command,
    sequence: u8,
    payload: &[u8],
) {
    if let Ok(frame) = Frame::response(command, sequence, payload) {
        if let Ok(len) = frame.encode(output) {
            let _ = services.write(&output[..len]);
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
                let raw = &mut self.raw;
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
                        Dispatch::ReplyThenPowerOff(response) => {
                            if let Ok(len) = response.encode(output) {
                                let _ = services.write(&output[..len]);
                            }
                            services.delay_ms(100);
                            services.power_off();
                        }
                        Dispatch::FpgaInfo { sequence } => {
                            let payload = match services.fpga_info() {
                                Some(info) => {
                                    encode_fpga_info(info.idcode, info.usercode, info.status)
                                }
                                None => encode_fpga_info(0, 0, 0xffff_ffff),
                            };
                            reply(services, output, Command::FpgaInfo, sequence, &payload);
                        }
                        Dispatch::FpgaSscTest { sequence, mode } => {
                            let payload = match services.ssc_test(mode) {
                                Some(capture) => encode_fpga_ssc(
                                    capture.captured,
                                    capture.remaining,
                                    &capture.sample,
                                ),
                                None => encode_fpga_ssc(0, 0, &[0xff; 32]),
                            };
                            reply(services, output, Command::FpgaSscTest, sequence, &payload);
                        }
                        Dispatch::FelicaPoll {
                            sequence,
                            system_code,
                        } => {
                            let request = pm5_felica::poll_request(system_code, 0);
                            let result = if services.field_on() {
                                services.delay_ms(100);
                                let captured = services.transceive(&request, raw);
                                services.field_off();
                                match captured {
                                    Some(len) => pm5_felica::parse_poll(&raw[..len]),
                                    None => pm5_felica::PollResult::hardware_error(),
                                }
                            } else {
                                pm5_felica::PollResult::hardware_error()
                            };
                            let payload = encode_felica_poll(
                                result.status,
                                result.state,
                                result.len,
                                result.crc_ok,
                                result.raw_len,
                                &result.raw,
                                &result.idm,
                                &result.pmm,
                            );
                            reply(services, output, Command::FelicaPoll, sequence, &payload);
                        }
                        Dispatch::Ignore => {}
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
