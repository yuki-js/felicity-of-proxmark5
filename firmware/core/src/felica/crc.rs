//! CRC-16/XMODEM for FeliCa frames.

/// CRC-16/XMODEM used by FeliCa: polynomial 0x1021, initial value 0,
/// no final XOR.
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

/// Returns true when the FeliCa CRC over `data` is zero.
pub fn check_crc(data: &[u8]) -> bool {
    crc16_xmodem(data) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLL_PAYLOAD: [u8; 18] = [
        0x12, 0x01, 0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03, 0x03, 0x32, 0x42, 0x82, 0x82,
        0x47, 0xaa, 0xff,
    ];

    #[test]
    fn check_value() {
        assert_eq!(crc16_xmodem(b"123456789"), 0x31c3);
    }

    #[test]
    fn matches_captured_poll_response() {
        assert_eq!(crc16_xmodem(&POLL_PAYLOAD), 0x029b);
    }

    #[test]
    fn accepts_payload_with_crc() {
        let mut data = [0u8; 20];
        data[..18].copy_from_slice(&POLL_PAYLOAD);
        data[18] = 0x02;
        data[19] = 0x9b;
        assert!(check_crc(&data));
    }
}
