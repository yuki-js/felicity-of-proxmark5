//! RC-S380 target mode: full command emulation and polling-only answers.

use std::error::Error;

use felica::ServiceCode;
use felica::felica_standard::{
    EmulatedArea, EmulatedService, EmulatedSystem, FelicaStandardEmulator, Type3TagPollingResult,
};

use crate::reader::{TARGET_IDM, TARGET_PMM, TARGET_SYSTEM_CODE, local_target_212f, open_device};

/// Listen window for [`poll_target`]. Long enough to receive a Polling frame
/// and send SENSF_RES, short enough not to miss the next poll of a reader that
/// polls every 200 ms.
const POLL_TARGET_WINDOW_SECONDS: f32 = 0.05;

/// Emulates a FeliCa Standard card and serves poll and command sequences.
pub(crate) fn emulate() -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;

    let mut system = EmulatedSystem::new(TARGET_SYSTEM_CODE, TARGET_IDM, TARGET_PMM)?;
    system.add_service(EmulatedService::new(ServiceCode::new(0x0048), 12))?;

    let mut area = EmulatedArea::new(0x1000, 0x1FFF)?;
    area.add_service(EmulatedService::new(ServiceCode::new(0x1009), 8))?;
    system.add_area(area)?;

    let mut emulator = FelicaStandardEmulator::new();
    emulator.add_system(system);

    let target = local_target_212f()?;
    eprintln!(
        "emulating FeliCa Standard system 0x{TARGET_SYSTEM_CODE:04X}; waiting for an initiator"
    );

    let mut waits = 0u32;
    loop {
        let local = match device.listen_type_f(&target, 1.0, |request| {
            eprintln!(
                "polling request: system=0x{:04X} request=0x{:02X} raw={}",
                request.system_code,
                request.request_code,
                hex::encode(&request.raw)
            );
            emulator.polling_response(request.system_code, request.request_code)
        })? {
            Some(local) => {
                waits = 0;
                local
            }
            None => {
                waits += 1;
                if waits.is_multiple_of(5) {
                    eprintln!("still waiting for an initiator ({waits} s)");
                }
                continue;
            }
        };

        let Some(first_frame) = local.data.tt3_cmd else {
            eprintln!("initiator detected without a first frame");
            continue;
        };

        eprintln!("first frame: {}", hex::encode(&first_frame));
        let mut next_frame = Some(first_frame);
        while let Some(frame) = next_frame {
            let response = match emulator.handle_frame(&frame) {
                Some(response) => response,
                None => {
                    eprintln!("no response for command, ending session");
                    break;
                }
            };
            eprintln!("response: {}", hex::encode(&response));
            next_frame = device.send_response_receive_command(&response, 1000)?;
            if let Some(next) = next_frame.as_ref() {
                eprintln!("next frame: {}", hex::encode(next));
            }
        }

        emulator.power_off();
    }
}

/// Answers repeated Polling frames and nothing else.
///
/// `listen_type_f` with a 1 s window sends SENSF_RES but keeps waiting inside
/// the window for a follow-up command. A reader that only polls then waits
/// until the window expires, so most polls arrive while the target is not
/// listening. A 50 ms window returns to the start of the listen quickly, so the
/// next poll is caught. Use `emulate` when the reader sends Request Service or
/// Read after Polling.
pub(crate) fn poll_target() -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;
    let target = local_target_212f()?;

    println!(
        "poll-target: answering Polling as idm={} pmm={}; press Ctrl-C to stop",
        hex::encode(TARGET_IDM),
        hex::encode(TARGET_PMM)
    );

    let mut polls = 0u32;
    loop {
        let local = device.listen_type_f(&target, POLL_TARGET_WINDOW_SECONDS, |request| {
            polls += 1;
            println!(
                "polling request #{polls}: system=0x{:04X} request=0x{:02X} time_slots=0x{:02X} raw={}",
                request.system_code,
                request.request_code,
                request.time_slots,
                hex::encode(&request.raw)
            );
            if !polling_system_matches(request.system_code, TARGET_SYSTEM_CODE) {
                println!(
                    "poll-target: ignored system 0x{:04X}; the profile system is 0x{TARGET_SYSTEM_CODE:04X}",
                    request.system_code
                );
                return None;
            }
            Some(Type3TagPollingResult {
                idm: TARGET_IDM.to_vec(),
                pmm: TARGET_PMM.to_vec(),
                optional: Vec::new(),
            })
        })?;

        if local.is_some() {
            println!(
                "poll-target: ignored a follow-up command; use `emulate` for command sequences"
            );
        }
    }
}

/// Returns true when a Polling system code names the profile system, with
/// `0xFF` in either byte matching any value (U-MAN 4.3.1).
fn polling_system_matches(request: u16, system: u16) -> bool {
    let request = request.to_be_bytes();
    let system = system.to_be_bytes();
    (request[0] == 0xff || request[0] == system[0])
        && (request[1] == 0xff || request[1] == system[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polling_system_matches_uses_wildcard_bytes() {
        assert!(polling_system_matches(0xffff, 0x0123));
        assert!(polling_system_matches(0x0123, 0x0123));
        assert!(polling_system_matches(0x01ff, 0x0123));
        assert!(polling_system_matches(0xff23, 0x0123));
        assert!(!polling_system_matches(0x0003, 0x0123));
        assert!(!polling_system_matches(0x0124, 0x0123));
    }
}
