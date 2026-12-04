use super::*;
use proptest::prelude::*;
use std::vec;
use std::vec::Vec;

#[test]
fn frame_round_trip() {
    let frame = Frame::request(Command::FelicaPoll, 7, &[0xff, 0xff]).unwrap();
    let mut encoded = [0u8; 64];
    let len = frame.encode(&mut encoded).unwrap();
    let (decoded, consumed) = Frame::decode(&encoded[..len]).unwrap();

    assert_eq!(consumed, len);
    assert_eq!(decoded.command, Command::FelicaPoll as u8);
    assert_eq!(decoded.sequence, 7);
    assert_eq!(decoded.payload(), &[0xff, 0xff]);
}

#[test]
fn decoder_handles_byte_by_byte() {
    let frame = Frame::request(Command::Ping, 3, &[]).unwrap();
    let mut encoded = [0u8; 64];
    let len = frame.encode(&mut encoded).unwrap();

    let mut decoder = Decoder::new();
    let mut frames = Vec::new();
    for &byte in &encoded[..len] {
        decoder.feed(&[byte], |frame| frames.push(frame));
    }

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].command, Command::Ping as u8);
    assert_eq!(frames[0].sequence, 3);
}

#[test]
fn decoder_resynchronises_after_garbage() {
    let frame = Frame::request(Command::GetInfo, 4, &[]).unwrap();
    let mut encoded = [0u8; 64];
    let len = frame.encode(&mut encoded).unwrap();

    let mut input = Vec::new();
    input.extend_from_slice(&[0x00, 0xaa, 0x5a, 0xa5]);
    input.extend_from_slice(&encoded[..len]);

    let mut decoder = Decoder::new();
    let mut frames = Vec::new();
    decoder.feed(&input, |frame| frames.push(frame));

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].command, Command::GetInfo as u8);
    assert_eq!(frames[0].sequence, 4);
}

#[test]
fn decoder_rejects_bad_crc() {
    let frame = Frame::request(Command::Ping, 5, &[]).unwrap();
    let mut encoded = [0u8; 64];
    let len = frame.encode(&mut encoded).unwrap();
    encoded[len - 1] ^= 0xff;

    let mut decoder = Decoder::new();
    let mut frames = Vec::new();
    decoder.feed(&encoded[..len], |frame| frames.push(frame));

    assert!(frames.is_empty());
}

proptest! {
    #[test]
    fn frame_round_trip_any(
        command in any::<u8>(),
        sequence in any::<u8>(),
        payload in proptest::collection::vec(any::<u8>(), 0..=MAX_PAYLOAD),
    ) {
        let mut frame = Frame::new(command, sequence);
        frame.set_payload(&payload).unwrap();
        let mut encoded = vec![0u8; HEADER_SIZE + payload.len() + CRC_SIZE];
        let len = frame.encode(&mut encoded).unwrap();
        let (decoded, consumed) = Frame::decode(&encoded[..len]).unwrap();

        prop_assert_eq!(consumed, len);
        prop_assert_eq!(decoded.command, command);
        prop_assert_eq!(decoded.sequence, sequence);
        prop_assert_eq!(decoded.payload(), &payload[..]);
    }

    #[test]
    fn decoder_handles_byte_by_byte_any(
        command in any::<u8>(),
        sequence in any::<u8>(),
        payload in proptest::collection::vec(any::<u8>(), 0..=256),
    ) {
        let mut frame = Frame::new(command, sequence);
        frame.set_payload(&payload).unwrap();
        let mut encoded = vec![0u8; HEADER_SIZE + payload.len() + CRC_SIZE];
        let len = frame.encode(&mut encoded).unwrap();

        let mut decoder = Decoder::new();
        let mut frames = Vec::new();
        for &byte in &encoded[..len] {
            decoder.feed(&[byte], |frame| frames.push(frame));
        }

        prop_assert_eq!(frames.len(), 1);
        prop_assert_eq!(frames[0].command, command);
        prop_assert_eq!(frames[0].sequence, sequence);
        prop_assert_eq!(frames[0].payload(), &payload[..]);
    }

    #[test]
    fn decoder_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..=4096)) {
        let mut decoder = Decoder::new();
        decoder.feed(&bytes, |_| {});
    }
}
