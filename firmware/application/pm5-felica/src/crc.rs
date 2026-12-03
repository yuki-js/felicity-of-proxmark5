//! CRC-16/XMODEM for FeliCa frames.

use crc::{CRC_16_XMODEM, Crc};

const CRC: Crc<u16> = Crc::<u16>::new(&CRC_16_XMODEM);

/// CRC-16/XMODEM: polynomial 0x1021, initial value 0, no reflection.
pub fn crc16_xmodem(data: &[u8]) -> u16 {
    CRC.checksum(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::GOLDEN;

    #[test]
    fn crc_covers_length_data_and_crc() {
        assert_eq!(crc16_xmodem(&GOLDEN[2..]), 0);
    }
}
