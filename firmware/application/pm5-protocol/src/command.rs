//! Request command numbers.

/// Request command numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    /// Empty request, empty response.
    Ping = 0x01,
    /// Returns the TLV capability payload.
    GetInfo = 0x02,
    /// Acknowledges, then releases the PM5 power latch.
    PowerOff = 0x03,
    /// Acknowledges, then resets into the bootrom.
    RebootBootloader = 0x0f,
    /// FeliCa polling. Reserved for the FeliCa stage.
    FelicaPoll = 0x10,
    /// Read Without Encryption from a polled FeliCa card.
    FelicaRead = 0x11,
    /// ISO14443B REQB. Reserved.
    Iso14443bReqB = 0x20,
    /// Reads the Gowin IDCODE, USERCODE, and status. Reserved.
    FpgaInfo = 0x30,
    /// Captures one SSC test buffer. Reserved.
    FpgaSscTest = 0x31,
    /// Listens as an ISO18092 target and answers polling requests.
    FelicaEmulate = 0x32,
    /// Sets the PM5 BOOST PWM low-count.
    FpgaSetPwm = 0x33,
    /// Reads the stored card profile in chunks.
    GetProfile = 0x34,
    /// Writes the card profile to flash in chunks.
    SetProfile = 0x35,
    /// Reports the BWM transport state.
    BwmStatus = 0x41,
    /// Reports battery and charger telemetry.
    BatteryStatus = 0x42,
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
            0x03 => Self::PowerOff,
            0x0f => Self::RebootBootloader,
            0x10 => Self::FelicaPoll,
            0x11 => Self::FelicaRead,
            0x20 => Self::Iso14443bReqB,
            0x30 => Self::FpgaInfo,
            0x31 => Self::FpgaSscTest,
            0x32 => Self::FelicaEmulate,
            0x33 => Self::FpgaSetPwm,
            0x34 => Self::GetProfile,
            0x35 => Self::SetProfile,
            0x41 => Self::BwmStatus,
            0x42 => Self::BatteryStatus,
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
        assert_eq!(Command::GetInfo.response(), 0x82);
        assert_eq!(Command::PowerOff.response(), 0x83);
        assert_eq!(Command::RebootBootloader.response(), 0x8f);
    }

    #[test]
    fn from_u8_is_exact() {
        assert_eq!(Command::from_u8(0x01), Some(Command::Ping));
        assert_eq!(Command::from_u8(0x02), Some(Command::GetInfo));
        assert_eq!(Command::from_u8(0x03), Some(Command::PowerOff));
        assert_eq!(Command::from_u8(0x0f), Some(Command::RebootBootloader));
        assert_eq!(Command::from_u8(0x34), Some(Command::GetProfile));
        assert_eq!(Command::from_u8(0x35), Some(Command::SetProfile));
        assert_eq!(Command::from_u8(0x00), None);
        assert_eq!(Command::from_u8(0x81), None);
    }
}
