//! Host protocol command numbers.

/// Request command numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Empty request, empty response.
    Ping = 0x01,
    /// Returns the firmware capability JSON.
    GetInfo = 0x02,
    /// Acknowledges, then resets into the bootrom.
    RebootBootloader = 0x0f,
    /// FeliCa polling request.
    FelicaPoll = 0x10,
    /// ISO14443B REQB. Reserved; not implemented yet.
    Iso14443bReqB = 0x20,
    /// ISO14443A REQA. Reserved; not implemented yet.
    Iso14443aReqA = 0x21,
    /// Reads the Gowin IDCODE, USERCODE, and status.
    FpgaInfo = 0x30,
    /// Captures one SSC test buffer.
    FpgaSscTest = 0x31,
}

impl Command {
    /// Returns the response command byte for this request.
    pub fn response(self) -> u8 {
        self as u8 | 0x80
    }

    /// Converts a request byte to a command.
    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0x01 => Self::Ping,
            0x02 => Self::GetInfo,
            0x0f => Self::RebootBootloader,
            0x10 => Self::FelicaPoll,
            0x20 => Self::Iso14443bReqB,
            0x21 => Self::Iso14443aReqA,
            0x30 => Self::FpgaInfo,
            0x31 => Self::FpgaSscTest,
            _ => return None,
        })
    }

    /// Returns true when the command byte is a response.
    pub fn is_response(value: u8) -> bool {
        value & 0x80 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_sets_the_high_bit() {
        assert_eq!(Command::Ping.response(), 0x81);
        assert_eq!(Command::FelicaPoll.response(), 0x90);
        assert_eq!(Command::FpgaInfo.response(), 0xb0);
    }

    #[test]
    fn from_u8_is_exact() {
        assert_eq!(Command::from_u8(0x01), Some(Command::Ping));
        assert_eq!(Command::from_u8(0x10), Some(Command::FelicaPoll));
        assert_eq!(Command::from_u8(0x31), Some(Command::FpgaSscTest));
        assert_eq!(Command::from_u8(0x00), None);
        assert_eq!(Command::from_u8(0x90), None);
    }

    #[test]
    fn response_flag_is_detected() {
        assert!(!Command::is_response(0x10));
        assert!(Command::is_response(0x90));
    }
}
