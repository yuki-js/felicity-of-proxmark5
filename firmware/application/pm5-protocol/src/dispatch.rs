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
    /// Read the stored card profile in chunks.
    GetProfile {
        /// Request sequence number.
        sequence: u8,
        /// Byte offset into the stored profile envelope.
        offset: u16,
    },
    /// Write the card profile to flash in chunks.
    SetProfile {
        /// Request sequence number.
        sequence: u8,
        /// Total size of the profile envelope.
        total: u16,
        /// Byte offset of this chunk.
        offset: u16,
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
        Command::GetProfile => {
            let payload = request.payload();
            let offset = if payload.len() >= 2 {
                u16::from_le_bytes([payload[0], payload[1]])
            } else {
                0
            };
            Dispatch::GetProfile {
                sequence: request.sequence,
                offset,
            }
        }
        Command::SetProfile => {
            let payload = request.payload();
            let (total, offset) = if payload.len() >= 4 {
                (
                    u16::from_le_bytes([payload[0], payload[1]]),
                    u16::from_le_bytes([payload[2], payload[3]]),
                )
            } else {
                (0, 0)
            };
            Dispatch::SetProfile {
                sequence: request.sequence,
                total,
                offset,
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
    fn get_profile_carries_offset() {
        let request = Frame::request(Command::GetProfile, 20, &[0x34, 0x12]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::GetProfile {
                sequence: 20,
                offset: 0x1234
            }
        ));
    }

    #[test]
    fn set_profile_carries_total_and_offset() {
        let request = Frame::request(Command::SetProfile, 21, &[0x78, 0x56, 0x34, 0x12, 0xaa]).unwrap();
        assert!(matches!(
            dispatch(&request),
            Dispatch::SetProfile {
                sequence: 21,
                total: 0x5678,
                offset: 0x1234
            }
        ));
    }
}
