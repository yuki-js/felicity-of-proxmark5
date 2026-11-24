//! FeliCa transactions over the PM5 services.

use pm5_hal::{Clock, FelicaTarget, Iso18092};
use pm5_system::Services;

/// Sends one polling request and parses the captured response.
pub(crate) fn poll(
    services: &mut Services,
    system_code: u16,
    raw: &mut [u8; 16384],
) -> pm5_felica::PollResult {
    let request = pm5_felica::poll_request(system_code, 0);
    if services.field_on() {
        services.delay_ms(100);
        let captured = services.transceive(&request, raw);
        services.field_off();
        match captured {
            Some(len) => pm5_felica::parse_poll(&raw[..len]),
            None => pm5_felica::PollResult::hardware_error(),
        }
    } else {
        pm5_felica::PollResult::hardware_error()
    }
}

/// Listens as a FeliCa target and answers the commands in the fixed profile.
pub(crate) fn run_emulate(services: &mut Services, seconds: u8, slot_offset: i16) -> (u16, u16) {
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
                    if !pm5_felica::polling_system_matches(
                        system_code,
                        pm5_felica::TARGET_SYSTEM_CODE,
                    ) {
                        None
                    } else {
                        let request_code = parser.frame()[6];
                        let response_system = if request_code == 0x01 {
                            pm5_felica::TARGET_SYSTEM_CODE
                        } else {
                            system_code
                        };
                        let (poll, poll_len) = pm5_felica::poll_response(
                            &pm5_felica::TARGET_IDM,
                            &pm5_felica::TARGET_PMM,
                            request_code,
                            response_system,
                        );
                        pm5_felica::target_response_frame(&poll[..poll_len])
                    }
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
