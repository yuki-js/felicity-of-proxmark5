//! Shared fixtures for the pm5-felica unit tests.

use crate::TARGET_IDM;
use crate::crc16_xmodem;

pub(crate) const GOLDEN: [u8; 22] = [
    0xb2, 0x4d, 0x12, 0x01, 0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03, 0x03, 0x32, 0x42, 0x82,
    0x82, 0x47, 0xaa, 0xff, 0x02, 0x9b,
];

pub(crate) fn reversed(value: u8) -> u8 {
    value.reverse_bits()
}

pub(crate) fn raw_stream(frame: &[u8]) -> std::vec::Vec<u8> {
    let mut out: std::vec::Vec<u8> = frame.iter().map(|&b| reversed(b)).collect();
    out.push(0);
    out
}

/// Builds one request frame around `data` (the bytes after the command).
pub(crate) fn target_request(command: u8, data: &[u8]) -> std::vec::Vec<u8> {
    let length = 2 + data.len();
    let mut frame = std::vec![0xb2, 0x4d, length as u8, command];
    frame.extend_from_slice(data);
    let crc = crc16_xmodem(&frame[2..]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame
}

pub(crate) fn target_data(extra: &[u8]) -> std::vec::Vec<u8> {
    let mut data = TARGET_IDM.to_vec();
    data.extend_from_slice(extra);
    data
}

/// Prepends `shift` zero bits to the LSB-first raw stream and repacks it
/// into bytes. This moves the sync away from a byte boundary.
pub(crate) fn shift_bits(raw: &[u8], shift: usize) -> std::vec::Vec<u8> {
    let mut bits: std::vec::Vec<u8> = std::vec::Vec::new();
    for _ in 0..shift {
        bits.push(0);
    }
    for &byte in raw {
        for bit in 0..8 {
            bits.push((byte >> bit) & 1);
        }
    }
    let mut out: std::vec::Vec<u8> = std::vec::Vec::new();
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for (index, &bit) in chunk.iter().enumerate() {
            byte |= bit << index;
        }
        out.push(byte);
    }
    out.push(0);
    out
}
