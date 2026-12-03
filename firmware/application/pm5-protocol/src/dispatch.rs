//! Command routing for the first USB/protocol milestone.

use crate::command::Command;
use crate::frame::Frame;
use crate::info::encode_info;

/// What the caller should do with the request.
// The response frame is 4 KiB by design; the firmware has no allocator, so
// boxing the large variant is not an option.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Dispatch {
    /// No response is defined for this command.
    Ignore,
    /// Encode and write this response.
    Reply(Frame),
    /// Encode and write this response, then reset into the bootrom.
    ReplyThenReboot(Frame),
    /// Encode and write this response, then release the power latch.
    ReplyThenPowerOff(Frame),
    /// Read the Gowin FPGA identification and reply with `FPGA_INFO`.
    FpgaInfo {
        /// Request sequence number.
        sequence: u8,
    },
    /// Run one SSC test and reply with `FPGA_SSC_TEST`.
    FpgaSscTest {
        /// Request sequence number.
        sequence: u8,
        /// Capture mode from the request payload.
        mode: u8,
    },
    /// Send a FeliCa polling request and reply with `FELICA_POLL`.
    FelicaPoll {
        /// Request sequence number.
        sequence: u8,
        /// System code from the request payload, defaulting to 0xFFFF.
        system_code: u16,
    },
    /// Poll a FeliCa card and read blocks without encryption.
    FelicaRead {
        /// Request sequence number.
        sequence: u8,
        /// System code from the request payload, defaulting to 0xFFFF.
        system_code: u16,
        /// Service code to read.
        service_code: u16,
        /// Number of block numbers in `blocks`.
        block_count: u8,
        /// Block numbers to read, valid up to `block_count`.
        blocks: [u16; 8],
    },
    /// Listen as a FeliCa target and reply with `FELICA_EMULATE`.
    FelicaEmulate {
        /// Request sequence number.
        sequence: u8,
        /// Seconds to listen, clamped to 1..=5.
        seconds: u8,
        /// Signed adjustment to the slot-0 response start, in SSC ticks.
        slot_offset: i16,
    },
    /// Set the PM5 BOOST PWM low-count.
    FpgaSetPwm {
        /// Request sequence number.
        sequence: u8,
        /// 12-bit PWM low-count.
        duty: u16,
    },
    /// Report the BWM transport state.
    BwmStatus {
        /// Request sequence number.
        sequence: u8,
    },
    /// Report battery and charger telemetry.
    BatteryStatus {
        /// Request sequence number.
        sequence: u8,
    },
}

/// Dispatches one request frame.
pub fn dispatch(request: &Frame) -> Dispatch {
    if Command::is_response(request.command) {
        return Dispatch::Ignore;
    }

    let Some(command) = Command::from_u8(request.command) else {
        return Dispatch::Ignore;
    };

    match command {
        Command::Ping => Dispatch::Reply(
            Frame::response(Command::Ping, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        Command::GetInfo => {
            let mut payload = [0u8; 96];
            let len = encode_info(&mut payload).expect("info response always fits");
            Dispatch::Reply(
                Frame::response(Command::GetInfo, request.sequence, &payload[..len])
                    .expect("info response always fits"),
            )
        }
        Command::PowerOff => Dispatch::ReplyThenPowerOff(
            Frame::response(Command::PowerOff, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        Command::RebootBootloader => Dispatch::ReplyThenReboot(
            Frame::response(Command::RebootBootloader, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        Command::FpgaInfo => Dispatch::FpgaInfo {
            sequence: request.sequence,
        },
        Command::FpgaSscTest => Dispatch::FpgaSscTest {
            sequence: request.sequence,
            mode: request.payload().first().copied().unwrap_or(0),
        },
        Command::FelicaPoll => {
            let payload = request.payload();
            let system_code = if payload.len() >= 2 {
                u16::from_le_bytes([payload[0], payload[1]])
            } else {
                0xffff
            };
            Dispatch::FelicaPoll {
                sequence: request.sequence,
                system_code,
            }
        }
        Command::FelicaRead => {
            let payload = request.payload();
            if payload.len() < 5 {
                return Dispatch::Ignore;
            }
            let system_code = u16::from_le_bytes([payload[0], payload[1]]);
            let service_code = u16::from_le_bytes([payload[2], payload[3]]);
            let block_count = payload[4] as usize;
            if block_count == 0 || block_count > 8 || payload.len() != 5 + block_count {
                return Dispatch::Ignore;
            }
            let mut blocks = [0u16; 8];
            for (i, block) in blocks.iter_mut().take(block_count).enumerate() {
                *block = u16::from(payload[5 + i]);
            }
            Dispatch::FelicaRead {
                sequence: request.sequence,
                system_code,
                service_code,
                block_count: block_count as u8,
                blocks,
            }
        }
        Command::FelicaEmulate => {
            let payload = request.payload();
            let seconds = payload.first().copied().unwrap_or(1).clamp(1, 5);
            let slot_offset = if payload.len() >= 3 {
                i16::from_le_bytes([payload[1], payload[2]])
            } else {
                0
            };
            Dispatch::FelicaEmulate {
                sequence: request.sequence,
                seconds,
                slot_offset,
            }
        }
        Command::FpgaSetPwm => {
            let payload = request.payload();
            let duty = if payload.len() >= 2 {
                u16::from_le_bytes([payload[0], payload[1]]) & 0x0fff
            } else {
                0x0800
            };
            Dispatch::FpgaSetPwm {
                sequence: request.sequence,
                duty,
            }
        }
        Command::BwmStatus => Dispatch::BwmStatus {
            sequence: request.sequence,
        },
        Command::BatteryStatus => Dispatch::BatteryStatus {
            sequence: request.sequence,
        },
        _ => Dispatch::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::INFO_NAME;

    #[test]
    fn ping_replies_with_empty_payload() {
        let request = Frame::request(Command::Ping, 7, &[]).unwrap();
        match dispatch(&request) {
            Dispatch::Reply(response) => {
                assert_eq!(response.command, Command::Ping.response());
                assert_eq!(response.sequence, 7);
                assert!(response.payload().is_empty());
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn get_info_replies_with_tlv() {
        let request = Frame::request(Command::GetInfo, 8, &[]).unwrap();
        let response = match dispatch(&request) {
            Dispatch::Reply(response) => response,
            other => panic!("unexpected dispatch: {other:?}"),
        };

        assert_eq!(response.command, Command::GetInfo.response());
        let payload = response.payload();
        assert_eq!(payload[0], 1);
        let name_len = payload[1] as usize;
        assert_eq!(&payload[2..2 + name_len], INFO_NAME);
        assert!(payload.len() > 2 + name_len);
    }

    #[test]
    fn reboot_is_reply_then_reboot() {
        let request = Frame::request(Command::RebootBootloader, 9, &[]).unwrap();
        match dispatch(&request) {
            Dispatch::ReplyThenReboot(response) => {
                assert_eq!(response.command, Command::RebootBootloader.response());
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn power_off_is_reply_then_power_off() {
        let request = Frame::request(Command::PowerOff, 15, &[]).unwrap();
        match dispatch(&request) {
            Dispatch::ReplyThenPowerOff(response) => {
                assert_eq!(response.command, Command::PowerOff.response());
                assert_eq!(response.sequence, 15);
                assert!(response.payload().is_empty());
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn felica_emulate_clamps_the_seconds() {
        let request = Frame::request(Command::FelicaEmulate, 12, &[9, 0xfe, 0xff]).unwrap();
        match dispatch(&request) {
            Dispatch::FelicaEmulate {
                sequence,
                seconds,
                slot_offset,
            } => {
                assert_eq!(sequence, 12);
                assert_eq!(seconds, 5);
                assert_eq!(slot_offset, -2);
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn fpga_set_pwm_parses_and_masks() {
        let request = Frame::request(Command::FpgaSetPwm, 14, &[0xff, 0x1f]).unwrap();
        match dispatch(&request) {
            Dispatch::FpgaSetPwm { sequence, duty } => {
                assert_eq!(sequence, 14);
                assert_eq!(duty, 0x0fff);
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn unknown_and_response_commands_are_ignored() {
        assert!(matches!(dispatch(&Frame::new(0x7f, 1)), Dispatch::Ignore));
        assert!(matches!(
            dispatch(&Frame::new(Command::Ping.response(), 2)),
            Dispatch::Ignore
        ));
        assert!(matches!(
            dispatch(&Frame::request(Command::Iso14443bReqB, 3, &[]).unwrap()),
            Dispatch::Ignore
        ));
    }

    #[test]
    fn fpga_info_is_an_action() {
        let request = Frame::request(Command::FpgaInfo, 10, &[]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::FpgaInfo { sequence: 10 }
        ));
    }

    #[test]
    fn fpga_ssc_test_carries_the_mode() {
        let request = Frame::request(Command::FpgaSscTest, 11, &[2]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::FpgaSscTest {
                sequence: 11,
                mode: 2
            }
        ));

        let request = Frame::request(Command::FpgaSscTest, 12, &[]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::FpgaSscTest {
                sequence: 12,
                mode: 0
            }
        ));
    }

    #[test]
    fn felica_poll_carries_the_system_code() {
        let request = Frame::request(Command::FelicaPoll, 13, &[0x34, 0x12]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::FelicaPoll {
                sequence: 13,
                system_code: 0x1234
            }
        ));

        let request = Frame::request(Command::FelicaPoll, 14, &[]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::FelicaPoll {
                sequence: 14,
                system_code: 0xffff
            }
        ));
    }

    #[test]
    fn felica_read_parses_payload() {
        let request = Frame::request(
            Command::FelicaRead,
            20,
            &[0x34, 0x12, 0x0b, 0x00, 2, 0, 1],
        )
        .unwrap();
        match dispatch(&request) {
            Dispatch::FelicaRead {
                sequence,
                system_code,
                service_code,
                block_count,
                blocks,
            } => {
                assert_eq!(sequence, 20);
                assert_eq!(system_code, 0x1234);
                assert_eq!(service_code, 0x000b);
                assert_eq!(block_count, 2);
                assert_eq!(blocks[0], 0);
                assert_eq!(blocks[1], 1);
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }

        let bad = Frame::request(Command::FelicaRead, 21, &[0x00, 0x00]).unwrap();
        assert!(matches!(dispatch(&bad), Dispatch::Ignore));
    }
}
