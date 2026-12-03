//! Host protocol frame encoding, decoding, and streaming resynchronisation.

use crc::{CRC_16_IBM_3740, Crc};

use super::command::Command;

const CRC: Crc<u16> = Crc::<u16>::new(&CRC_16_IBM_3740);

/// First magic byte.
pub const MAGIC0: u8 = 0xa5;
/// Second magic byte.
pub const MAGIC1: u8 = 0x5a;
/// Protocol version.
pub const VERSION: u8 = 1;
/// Header length.
pub const HEADER_SIZE: usize = 7;
/// Maximum payload length.
pub const MAX_PAYLOAD: usize = 4096;
/// CRC length.
pub const CRC_SIZE: usize = 2;
/// Maximum frame length.
pub const MAX_FRAME: usize = HEADER_SIZE + MAX_PAYLOAD + CRC_SIZE;

/// Protocol errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The input ended before the frame was complete.
    TooShort,
    /// The magic bytes do not match.
    BadMagic,
    /// The version is not supported.
    BadVersion(u8),
    /// The payload length exceeds [`MAX_PAYLOAD`].
    PayloadTooLarge(usize),
    /// The CRC does not match.
    BadCrc {
        /// CRC read from the frame.
        got: u16,
        /// CRC computed over the frame.
        want: u16,
    },
    /// The output buffer is too small.
    BufferTooSmall,
}

/// One protocol frame.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Protocol version.
    pub version: u8,
    /// Command byte, including the response flag for responses.
    pub command: u8,
    /// Sequence number.
    pub sequence: u8,
    payload: [u8; MAX_PAYLOAD],
    payload_len: usize,
}

impl Frame {
    /// Creates an empty frame.
    pub fn new(command: u8, sequence: u8) -> Self {
        Self {
            version: VERSION,
            command,
            sequence,
            payload: [0; MAX_PAYLOAD],
            payload_len: 0,
        }
    }

    /// Creates a request frame.
    pub fn request(command: Command, sequence: u8, payload: &[u8]) -> Result<Self, Error> {
        let mut frame = Self::new(command as u8, sequence);
        frame.set_payload(payload)?;
        Ok(frame)
    }

    /// Creates a response frame.
    pub fn response(command: Command, sequence: u8, payload: &[u8]) -> Result<Self, Error> {
        let mut frame = Self::new(command.response(), sequence);
        frame.set_payload(payload)?;
        Ok(frame)
    }

    /// Returns the payload.
    pub fn payload(&self) -> &[u8] {
        &self.payload[..self.payload_len]
    }

    /// Replaces the payload.
    pub fn set_payload(&mut self, data: &[u8]) -> Result<(), Error> {
        if data.len() > MAX_PAYLOAD {
            return Err(Error::PayloadTooLarge(data.len()));
        }
        self.payload[..data.len()].copy_from_slice(data);
        self.payload_len = data.len();
        Ok(())
    }

    /// Encodes the frame into `out` and returns the encoded length.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, Error> {
        let total = HEADER_SIZE + self.payload_len + CRC_SIZE;
        if out.len() < total {
            return Err(Error::BufferTooSmall);
        }

        out[0] = MAGIC0;
        out[1] = MAGIC1;
        out[2] = self.version;
        out[3] = self.command;
        out[4] = self.sequence;
        out[5..7].copy_from_slice(&(self.payload_len as u16).to_le_bytes());
        out[HEADER_SIZE..HEADER_SIZE + self.payload_len]
            .copy_from_slice(&self.payload[..self.payload_len]);

        let crc = crc16_ccitt_false(&out[..HEADER_SIZE + self.payload_len]);
        out[HEADER_SIZE + self.payload_len..total].copy_from_slice(&crc.to_le_bytes());
        Ok(total)
    }

    /// Decodes one complete frame and returns it with the bytes consumed.
    pub fn decode(data: &[u8]) -> Result<(Self, usize), Error> {
        if data.len() < HEADER_SIZE + CRC_SIZE {
            return Err(Error::TooShort);
        }
        if data[0] != MAGIC0 || data[1] != MAGIC1 {
            return Err(Error::BadMagic);
        }
        if data[2] != VERSION {
            return Err(Error::BadVersion(data[2]));
        }

        let payload_len = u16::from_le_bytes([data[5], data[6]]) as usize;
        if payload_len > MAX_PAYLOAD {
            return Err(Error::PayloadTooLarge(payload_len));
        }

        let total = HEADER_SIZE + payload_len + CRC_SIZE;
        if data.len() < total {
            return Err(Error::TooShort);
        }

        let want = crc16_ccitt_false(&data[..HEADER_SIZE + payload_len]);
        let got = u16::from_le_bytes([
            data[HEADER_SIZE + payload_len],
            data[HEADER_SIZE + payload_len + 1],
        ]);
        if got != want {
            return Err(Error::BadCrc { got, want });
        }

        let mut frame = Self::new(data[3], data[4]);
        frame.set_payload(&data[HEADER_SIZE..HEADER_SIZE + payload_len])?;
        Ok((frame, total))
    }
}

/// CRC-16/CCITT-FALSE: polynomial 0x1021, initial value 0xFFFF, no final XOR.
pub fn crc16_ccitt_false(data: &[u8]) -> u16 {
    CRC.checksum(data)
}

// The frame is 4 KiB by design. The firmware has no allocator, so boxing
// the large variant is not an option.
#[allow(clippy::large_enum_variant)]
enum Action {
    NeedMore,
    Skip(usize),
    Frame(Frame, usize),
}

/// Streaming frame decoder.
///
/// The decoder tolerates arbitrary chunking and resynchronises by skipping
/// one byte at a time when the magic, version, or CRC does not match.
#[derive(Debug, Clone)]
pub struct Decoder {
    buf: [u8; MAX_FRAME],
    len: usize,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    /// Creates an empty decoder.
    pub const fn new() -> Self {
        Self {
            buf: [0; MAX_FRAME],
            len: 0,
        }
    }

    /// Drops all buffered bytes.
    pub fn reset(&mut self) {
        self.len = 0;
    }

    /// Feeds bytes and calls `on_frame` for every complete valid frame.
    pub fn feed(&mut self, data: &[u8], mut on_frame: impl FnMut(Frame)) {
        for &byte in data {
            if self.len == MAX_FRAME {
                self.consume(1);
            }
            self.buf[self.len] = byte;
            self.len += 1;

            loop {
                match self.process() {
                    Action::NeedMore => break,
                    Action::Skip(n) => self.consume(n),
                    Action::Frame(frame, consumed) => {
                        self.consume(consumed);
                        on_frame(frame);
                    }
                }
            }
        }
    }

    fn process(&self) -> Action {
        if self.len < 2 {
            return Action::NeedMore;
        }
        if self.buf[0] != MAGIC0 || self.buf[1] != MAGIC1 {
            return Action::Skip(1);
        }
        if self.len < HEADER_SIZE {
            return Action::NeedMore;
        }
        if self.buf[2] != VERSION {
            return Action::Skip(1);
        }

        let payload_len = u16::from_le_bytes([self.buf[5], self.buf[6]]) as usize;
        if payload_len > MAX_PAYLOAD {
            return Action::Skip(1);
        }

        let total = HEADER_SIZE + payload_len + CRC_SIZE;
        if self.len < total {
            return Action::NeedMore;
        }

        let want = crc16_ccitt_false(&self.buf[..HEADER_SIZE + payload_len]);
        let got = u16::from_le_bytes([
            self.buf[HEADER_SIZE + payload_len],
            self.buf[HEADER_SIZE + payload_len + 1],
        ]);
        if got != want {
            return Action::Skip(1);
        }

        let mut frame = Frame::new(self.buf[3], self.buf[4]);
        frame.payload[..payload_len]
            .copy_from_slice(&self.buf[HEADER_SIZE..HEADER_SIZE + payload_len]);
        frame.payload_len = payload_len;
        Action::Frame(frame, total)
    }

    fn consume(&mut self, n: usize) {
        if n >= self.len {
            self.len = 0;
            return;
        }
        self.buf.copy_within(n..self.len, 0);
        self.len -= n;
    }
}

#[cfg(test)]
mod tests {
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
}
