#![no_std]
//! felicity-pm5 application logic.
//!
//! This crate is a library. The board image crate (`pm5-firmware`) owns the
//! reset entry, the linker script, and the final flashable binary.

use pm5_hal::{Clock, FelicaTarget, Fpga, Iso18092, Led, Leds, Power, Reboot, Usb};
use pm5_protocol::{
    Command, Decoder, Dispatch, Frame, dispatch, encode_felica_emulate, encode_felica_poll,
    encode_fpga_info, encode_fpga_ssc,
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
                        Dispatch::FelicaEmulate {
                            sequence,
                            seconds,
                            slot_offset,
                        } => {
                            let (requests, responses) =
                                run_felica_emulate(services, seconds, slot_offset);
                            let payload = encode_felica_emulate(requests, responses);
                            reply(services, output, Command::FelicaEmulate, sequence, &payload);
                        }
                        Dispatch::FpgaSetPwm { sequence, duty } => {
                            let ok = services.set_pwm(duty) as u8;
                            reply(services, output, Command::FpgaSetPwm, sequence, &[ok]);
                        }
                        Dispatch::Ignore => {}
                    });
            }

            services.delay_ms(10);
        }
    }
}

/// Listens as a FeliCa target and answers the commands in the fixed profile.
fn run_felica_emulate(services: &mut Services, seconds: u8, slot_offset: i16) -> (u16, u16) {
    /* U-MAN: the Polling response time (A) is 512 bit periods. Subtract the
     * upstream air-to-ARM and ARM-to-air delays so the preamble starts at A. */
    const SLOT0_TICKS: u32 = 512 - 5;
    /* U-MAN 2.3.4 bounds Request Service, Request Response, and Read Without
     * Encryption by the matching PMm response-time byte, not by a time slot.
     * The profile sets every PMm timing byte to ffh, which allows at least
     * about 155 ms for a one-item command; the slot-0 start (~2.4 ms) is well
     * inside that. Keeping one delay also leaves the slot_offset knob affecting
     * only Polling. */
    const COMMAND_TICKS: u32 = SLOT0_TICKS;
    const TICKS_PER_SECOND: u32 = 212_000;

    if !services.target_start() {
        return (0, 0);
    }

    let start = services.target_clock();
    let deadline = seconds as u32 * TICKS_PER_SECOND;
    let mut parser = pm5_felica::FelicaParser::new();
    let mut requests = 0u16;
    let mut responses = 0u16;

    while services.target_clock().wrapping_sub(start) < deadline {
        let Some((byte, clock)) = services.target_read() else {
            continue;
        };

        parser.feed(byte);
        if parser.state() != pm5_felica::State::Full {
            continue;
        }

        if parser.crc_ok() {
            let frame = &parser.frame()[..parser.len() as usize];
            let command = parser.frame()[3];
            let reply = match command {
                pm5_felica::CMD_POLLING if parser.len() == pm5_felica::POLL_FRAME_LEN as u16 => {
                    let system_code = u16::from_be_bytes([parser.frame()[4], parser.frame()[5]]);
                    let request_code = parser.frame()[6];
                    let (poll, poll_len) = pm5_felica::poll_response(
                        &pm5_felica::TARGET_IDM,
                        &pm5_felica::TARGET_PMM,
                        request_code,
                        system_code,
                    );
                    pm5_felica::target_response_frame(&poll[..poll_len])
                }
                pm5_felica::CMD_REQUEST_SERVICE => pm5_felica::request_service_response(frame),
                pm5_felica::CMD_REQUEST_RESPONSE => pm5_felica::request_response_response(frame),
                pm5_felica::CMD_READ_WITHOUT_ENCRYPTION => {
                    pm5_felica::read_without_encryption_response(frame)
                }
                _ => None,
            };

            if let Some((tx, len)) = reply {
                requests = requests.saturating_add(1);
                let delta = if command == pm5_felica::CMD_POLLING {
                    (SLOT0_TICKS as i32 + slot_offset as i32).max(0) as u32
                } else {
                    COMMAND_TICKS
                };
                if services.target_send_at(clock.wrapping_add(delta), &tx[..len]) {
                    responses = responses.saturating_add(1);
                }
            }
        }
        parser.reset();
    }

    services.target_stop();
    (requests, responses)
}

impl Default for FelicityApp {
    fn default() -> Self {
        Self::new()
    }
}
