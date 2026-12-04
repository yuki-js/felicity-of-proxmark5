//! `GET_INFO` TLV payload.
//!
//! Layout:
//!
//! ```text
//! u8 format_version = 1
//! u8 name_len
//! [u8; name_len] name
//! u8 entry_count
//! entry:
//!   u8 type
//!   u8 len
//!   [u8; len] value
//! ```
//!
//! Unknown entry types are skipped by the host using `len`. Entry types:
//! 0x01 build string, 0x02 firmware version (u32 LE), 0x10 protocol id,
//! 0x20 command id.

use crate::command::Command;

/// Current `GET_INFO` format version.
pub const INFO_FORMAT_VERSION: u8 = 1;
/// Product name returned by `GET_INFO`.
pub const INFO_NAME: &[u8] = b"felicity-pm5";
/// Build identifier.
pub const INFO_BUILD: &[u8] = b"rust";
/// Firmware version 0.1.0.
pub const INFO_VERSION: u32 = 0x0000_0100;
/// Protocols implemented by this firmware. 1 = FeliCa, 3 = ISO14443B.
pub const INFO_PROTOCOLS: &[u8] = &[1];
/// Commands implemented by this firmware.
pub const INFO_COMMANDS: &[u8] = &[
    Command::Ping as u8,
    Command::GetInfo as u8,
    Command::PowerOff as u8,
    Command::RebootBootloader as u8,
    Command::FelicaPoll as u8,
    Command::FelicaRead as u8,
    Command::FpgaInfo as u8,
    Command::FpgaSscTest as u8,
    Command::FelicaEmulate as u8,
    Command::FpgaSetPwm as u8,
    Command::GetProfile as u8,
    Command::SetProfile as u8,
    Command::BwmStatus as u8,
    Command::BatteryStatus as u8,
];

const TYPE_BUILD: u8 = 0x01;
const TYPE_VERSION: u8 = 0x02;
const TYPE_PROTOCOL: u8 = 0x10;
const TYPE_COMMAND: u8 = 0x20;

struct Writer<'a> {
    out: &'a mut [u8],
    pos: usize,
}

impl Writer<'_> {
    fn u8(&mut self, value: u8) -> Option<()> {
        if self.pos >= self.out.len() {
            return None;
        }
        self.out[self.pos] = value;
        self.pos += 1;
        Some(())
    }

    fn bytes(&mut self, data: &[u8]) -> Option<()> {
        if self.pos + data.len() > self.out.len() {
            return None;
        }
        self.out[self.pos..self.pos + data.len()].copy_from_slice(data);
        self.pos += data.len();
        Some(())
    }
}

/// Encodes the `GET_INFO` payload into `out` and returns its length.
pub fn encode_info(out: &mut [u8]) -> Option<usize> {
    let entry_count = 2 + INFO_PROTOCOLS.len() + INFO_COMMANDS.len();
    let mut writer = Writer { out, pos: 0 };

    writer.u8(INFO_FORMAT_VERSION)?;
    writer.u8(INFO_NAME.len() as u8)?;
    writer.bytes(INFO_NAME)?;
    writer.u8(entry_count as u8)?;

    writer.u8(TYPE_BUILD)?;
    writer.u8(INFO_BUILD.len() as u8)?;
    writer.bytes(INFO_BUILD)?;

    writer.u8(TYPE_VERSION)?;
    writer.u8(4)?;
    writer.bytes(&INFO_VERSION.to_le_bytes())?;

    for &protocol in INFO_PROTOCOLS {
        writer.u8(TYPE_PROTOCOL)?;
        writer.u8(1)?;
        writer.u8(protocol)?;
    }

    for &command in INFO_COMMANDS {
        writer.u8(TYPE_COMMAND)?;
        writer.u8(1)?;
        writer.u8(command)?;
    }

    Some(writer.pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tlv_layout_is_stable() {
        let mut payload = [0u8; 96];
        let len = encode_info(&mut payload).expect("info fits");

        let expected: [u8; 72] = [
            0x01, 0x0c, b'f', b'e', b'l', b'i', b'c', b'i', b't', b'y', b'-', b'p', b'm', b'5',
            0x11, 0x01, 0x04, b'r', b'u', b's', b't', 0x02, 0x04, 0x00, 0x01, 0x00, 0x00, 0x10,
            0x01, 0x01, 0x20, 0x01, 0x01, 0x20, 0x01, 0x02, 0x20, 0x01, 0x03, 0x20, 0x01, 0x0f,
            0x20, 0x01, 0x10, 0x20, 0x01, 0x11, 0x20, 0x01, 0x30, 0x20, 0x01, 0x31, 0x20, 0x01,
            0x32, 0x20, 0x01, 0x33, 0x20, 0x01, 0x34, 0x20, 0x01, 0x35, 0x20, 0x01, 0x41, 0x20,
            0x01, 0x42,
        ];

        assert_eq!(len, expected.len());
        assert_eq!(&payload[..len], &expected);
    }
}
