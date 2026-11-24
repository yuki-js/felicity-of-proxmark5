//! CRC-16/XMODEM for FeliCa frames.

/// CRC-16/XMODEM: polynomial 0x1021, initial value 0, no reflection.
pub fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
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
