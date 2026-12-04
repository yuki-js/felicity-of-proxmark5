//! FeliCa transactions over the PM5 services.

use pm5_platform_api::Platform;

/// Target SSC clock ticks in one second at 212 kbps.
const TICKS_PER_SECOND: u32 = 212_000;

/* U-MAN: the Polling response time (A) is 512 bit periods. Subtract the
 * upstream air-to-ARM and ARM-to-air delays so the preamble starts at A. */
const SLOT0_TICKS: u32 = 512 - 5;

/* U-MAN 2.3.4 bounds Request Service, Request Response, and Read Without
 * Encryption by the matching PMm response-time byte, not by a time slot.
 * The profile sets every PMm timing byte to ffh, which allows at least about
 * 155 ms for a one-item command; the slot-0 start (~2.4 ms) is well inside
 * that. Keeping one delay also leaves the slot offset knob affecting only
 * Polling. */
const COMMAND_TICKS: u32 = SLOT0_TICKS;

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

    let mut parser = pm5_felica::FelicaParser::new();
    let mut response = None;
    for &byte in &raw[..read_len] {
        parser.feed(byte);
        if parser.state() == pm5_felica::State::Full {
            if parser.crc_ok() {
                response = pm5_felica::parse_read_without_encryption_response(
                    &parser.frame()[..parser.len() as usize],
                );
            }
            parser.reset();
            if response.is_some() {
                break;
            }
        }
    }
    let Some(response) = response else {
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

/// A FeliCa target that answers the configured card profile without blocking.
///
/// The application starts it at boot and feeds it a slice of every main-loop
/// iteration. A command that needs the reader stops it and the main loop
/// starts it again afterwards.
pub(crate) struct Emulator {
    session: pm5_felica::TargetSession,
    parser: pm5_felica::FelicaParser,
    profile: pm5_felica::CardProfile,
    slot_offset: i16,
    active: bool,
    requests: u16,
    responses: u16,
}

impl Emulator {
    /// Creates an inactive emulator over the default profile.
    pub(crate) fn new() -> Self {
        let profile = crate::default_profile::student_card();
        Self {
            session: pm5_felica::TargetSession::new(profile.clone()),
            parser: pm5_felica::FelicaParser::new(),
            profile,
            slot_offset: 0,
            active: false,
            requests: 0,
            responses: 0,
        }
    }

    /// Returns true while target mode is listening.
    pub(crate) fn active(&self) -> bool {
        self.active
    }

    /// Sets the profile used when the emulator (re)starts.
    pub(crate) fn set_profile(&mut self, profile: pm5_felica::CardProfile) {
        self.profile = profile;
    }

    /// Starts target mode and resets the session to the current profile.
    pub(crate) fn start<P: Platform>(&mut self, services: &mut P) -> bool {
        if self.active {
            return true;
        }
        self.session = pm5_felica::TargetSession::new(self.profile.clone());
        self.parser.reset();
        self.active = services.target_start();
        self.active
    }

    /// Stops target mode.
    pub(crate) fn stop<P: Platform>(&mut self, services: &mut P) {
        if self.active {
            services.target_stop();
        }
        self.active = false;
    }

    /// Returns the request and response counts since the last reset.
    pub(crate) fn counts(&self) -> (u16, u16) {
        (self.requests, self.responses)
    }

    /// Clears the request and response counts.
    pub(crate) fn reset_counts(&mut self) {
        self.requests = 0;
        self.responses = 0;
    }

    /// Sets the Polling slot offset in SSC ticks.
    pub(crate) fn set_slot_offset(&mut self, slot_offset: i16) {
        self.slot_offset = slot_offset;
    }

    /// Drains the target receive buffer for about `ms` milliseconds.
    ///
    /// The loop spins on the non-blocking target read so no demodulated byte
    /// is lost between main-loop iterations.
    pub(crate) fn run_for<P: Platform>(&mut self, services: &mut P, ms: u32) {
        if !self.active {
            return;
        }
        let start = services.target_clock();
        let span = ms.saturating_mul(TICKS_PER_SECOND / 1000);
        while services.target_clock().wrapping_sub(start) < span {
            self.poll_once(services);
        }
    }

    fn poll_once<P: Platform>(&mut self, services: &mut P) {
        let Some((byte, clock)) = services.target_read() else {
            return;
        };

        self.parser.feed(byte);
        if self.parser.state() != pm5_felica::State::Full {
            return;
        }

        if self.parser.crc_ok() {
            let frame = &self.parser.frame()[..self.parser.len() as usize];
            if let Some(reply) = self.session.handle(frame) {
                self.requests = self.requests.saturating_add(1);
                let delta = if reply.polling {
                    (SLOT0_TICKS as i32 + self.slot_offset as i32).max(0) as u32
                } else {
                    COMMAND_TICKS
                };
                if services.target_send_at(clock.wrapping_add(delta), &reply.frame[..reply.len]) {
                    self.responses = self.responses.saturating_add(1);
                }
            }
        }
        self.parser.reset();
    }
}

/// Runs the target for `seconds` seconds and returns the request and response
/// counts.
pub(crate) fn run_emulate<P: Platform>(
    emulator: &mut Emulator,
    services: &mut P,
    profile: &pm5_felica::CardProfile,
    seconds: u8,
    slot_offset: i16,
) -> (u16, u16) {
    emulator.stop(services);
    emulator.set_profile(profile.clone());
    emulator.set_slot_offset(slot_offset);
    emulator.reset_counts();
    if !emulator.start(services) {
        return (0, 0);
    }

    let start = services.target_clock();
    let deadline = seconds as u32 * TICKS_PER_SECOND;
    while services.target_clock().wrapping_sub(start) < deadline {
        emulator.poll_once(services);
    }

    let counts = emulator.counts();
    emulator.stop(services);
    counts
}
