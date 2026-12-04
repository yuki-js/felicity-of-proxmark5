use pm5_platform_api::Platform;
use pm5_protocol::{Command, encode_felica_emulate, encode_felica_poll};

use super::{Link, reply};

pub(super) fn poll<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 256],
    raw: &mut [u8; 16384],
    sequence: u8,
    system_code: u16,
) {
    let result = crate::felica::poll(services, system_code, raw);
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
    reply(
        services,
        link,
        output,
        Command::FelicaPoll,
        sequence,
        &payload,
    );
}

pub(super) fn emulate<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 256],
    sequence: u8,
    seconds: u8,
    slot_offset: i16,
) {
    let (requests, responses) = crate::felica::run_emulate(services, seconds, slot_offset);
    let payload = encode_felica_emulate(requests, responses);
    reply(
        services,
        link,
        output,
        Command::FelicaEmulate,
        sequence,
        &payload,
    );
}
