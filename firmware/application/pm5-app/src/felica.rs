//! FeliCa transactions over the PM5 services.

use pm5_platform_api::Platform;

/// Result of a Read Without Encryption transaction.
pub(crate) struct ReadResult {
    pub status: u8,
    pub status_flag1: u8,
    pub status_flag2: u8,
    pub block_count: u8,
    pub blocks: [u8; 128],
}

impl ReadResult {
    fn error(status: u8) -> Self {
        Self {
            status,
            status_flag1: 0xff,
            status_flag2: 0xff,
            block_count: 0,
            blocks: [0u8; 128],
        }
    }
}

/// Sends one polling request and parses the captured response.
pub(crate) fn poll<P: Platform>(
    services: &mut P,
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

/// Polls a card and reads blocks without encryption.
pub(crate) fn read<P: Platform>(
    services: &mut P,
    system_code: u16,
    service_code: u16,
    block_numbers: &[u16],
    raw: &mut [u8; 16384],
) -> ReadResult {
    let poll_request = pm5_felica::poll_request(system_code, 0);
    if !services.field_on() {
        return ReadResult::error(2);
    }
    services.delay_ms(100);

    let Some(poll_len) = services.transceive(&poll_request, raw) else {
        services.field_off();
        return ReadResult::error(2);
    };
    let poll = pm5_felica::parse_poll(&raw[..poll_len]);
    if poll.status != 0 {
        services.field_off();
        return ReadResult::error(poll.status);
    }

    let Some((read_request, read_request_len)) =
        pm5_felica::read_without_encryption_request(&poll.idm, service_code, block_numbers)
    else {
        services.field_off();
        return ReadResult::error(2);
    };

    let Some(read_len) = services.transceive(&read_request[..read_request_len], raw) else {
        services.field_off();
        return ReadResult::error(2);
    };
    services.field_off();

    let Some(response) = pm5_felica::parse_read_without_encryption_response(&raw[..read_len])
    else {
        return ReadResult::error(1);
    };

    let mut out = ReadResult {
        status: 0,
        status_flag1: response.status_flag1,
        status_flag2: response.status_flag2,
        block_count: response.block_count,
        blocks: [0u8; 128],
    };
    let count = (response.block_count as usize).min(8);
    for i in 0..count {
        out.blocks[i * 16..(i + 1) * 16].copy_from_slice(&response.blocks[i]);
    }
    out
}

/// Listens as a FeliCa target and answers the commands in the fixed profile.
pub(crate) fn run_emulate<P: Platform>(
    services: &mut P,
    seconds: u8,
    slot_offset: i16,
) -> (u16, u16) {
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

    let mut session =
        pm5_felica::TargetSession::new(crate::default_profile::student_card());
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
            let reply = session.handle(frame);

            if let Some(reply) = reply {
                requests = requests.saturating_add(1);
                let delta = if reply.polling {
                    (SLOT0_TICKS as i32 + slot_offset as i32).max(0) as u32
                } else {
                    COMMAND_TICKS
                };
                if services.target_send_at(clock.wrapping_add(delta), &reply.frame[..reply.len]) {
                    responses = responses.saturating_add(1);
                }
            }
        }
        parser.reset();
    }

    services.target_stop();
    (requests, responses)
}
