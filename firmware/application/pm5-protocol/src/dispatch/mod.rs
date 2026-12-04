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
mod tests;
