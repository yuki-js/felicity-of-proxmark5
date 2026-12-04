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
            let mut payload = [0u8; 64];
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
mod tests;
