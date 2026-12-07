use pm5_platform_api::Platform;
use pm5_protocol::{Command, encode_felica_emulate, encode_felica_poll, encode_felica_read};

use super::{Link, reply};
use crate::felica::Emulator;

pub(super) fn poll<P: Platform>(
    emulator: &mut Emulator,
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    raw: &mut [u8; 16384],
    sequence: u8,
    system_code: u16,
) {
    /* The reader needs the FPGA modulation mode, so stop the target
     * for the transaction. The main loop starts it again. */
    emulator.stop(services);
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

#[allow(clippy::too_many_arguments)]
pub(super) fn read<P: Platform>(
    emulator: &mut Emulator,
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    raw: &mut [u8; 16384],
    sequence: u8,
    system_code: u16,
    service_code: u16,
    block_count: u8,
    blocks: &[u16; 8],
) {
    /* The reader needs the FPGA modulation mode, so stop the target
     * for the transaction. The main loop starts it again. */
    emulator.stop(services);
    let result = crate::felica::read(
        services,
        system_code,
        service_code,
        &blocks[..block_count as usize],
        raw,
    );
    let payload = encode_felica_read(
        result.status,
        result.status_flag1,
        result.status_flag2,
        result.block_count,
        &result.blocks[..result.block_count as usize * 16],
    );
    let payload_len = 4 + result.block_count as usize * 16;
    reply(
        services,
        link,
        output,
        Command::FelicaRead,
        sequence,
        &payload[..payload_len],
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emulate<P: Platform>(
    emulator: &mut Emulator,
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    profile: &pm5_felica::CardProfile,
    sequence: u8,
    seconds: u8,
    slot_offset: i16,
) {
    let (requests, responses) =
        crate::felica::run_emulate(emulator, services, profile, seconds, slot_offset);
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
