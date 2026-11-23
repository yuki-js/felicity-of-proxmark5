//! FeliCa frame parser.
//!
//! The parser takes the demodulated byte stream from the FPGA and rebuilds
//! one frame. It does not know about polling commands; that policy lives in
//! [`super::poll`].

use super::crc::check_crc;

/// FeliCa sync word.
pub const SYNC: u16 = 0xb24d;
/// Maximum RF frame size, including sync and CRC.
pub const MAX_FRAME: usize = 260;

/// Parser state. The discriminants match the C reference and the host
/// `FELICA_POLL` diagnostics.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Waiting for the first non-zero byte.
    Unsynced = 0,
    /// Shifting bytes until the 16-bit sync word appears.
    TryingSync = 1,
    /// Reading the length byte.
    GetLength = 2,
    /// Reading the command and payload bytes.
    GetData = 3,
    /// Reading the two CRC bytes.
    GetCrc = 4,
    /// A complete frame is available.
    Full = 5,
}

/// Detected line polarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    /// Not determined yet.
    Unknown,
    /// The stream was decoded as-is.
    Normal,
    /// The stream was inverted before decoding.
    Inverted,
}

/// FeliCa frame parser.
#[derive(Debug, Clone)]
pub struct Parser {
    state: State,
    shift_reg: u16,
    shift_reg_inv: u16,
    pos_cnt: usize,
    rem_len: i16,
    len: u16,
    byte_offset: u8,
    polarity: Polarity,
    crc_ok: bool,
    frame: [u8; MAX_FRAME],
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    /// Creates a parser in the unsynchronised state.
    pub const fn new() -> Self {
        Self {
            state: State::Unsynced,
            shift_reg: 0,
            shift_reg_inv: 0,
            pos_cnt: 0,
            rem_len: 0,
            len: 0,
            byte_offset: 0,
            polarity: Polarity::Unknown,
            crc_ok: false,
            frame: [0; MAX_FRAME],
        }
    }

    /// Drops the current frame and starts looking for a new sync word.
    pub fn reset(&mut self) {
        self.state = State::Unsynced;
        self.shift_reg = 0;
        self.shift_reg_inv = 0;
        self.pos_cnt = 0;
        self.rem_len = 0;
        self.len = 0;
        self.byte_offset = 0;
        self.polarity = Polarity::Unknown;
        self.crc_ok = false;
    }

    /// Processes one demodulated byte from the FPGA.
    pub fn feed(&mut self, byte: u8) {
        match self.state {
            State::Unsynced => {
                if byte != 0 {
                    let reflected = byte.reverse_bits();
                    self.shift_reg = reflected as u16;
                    self.shift_reg_inv = (!reflected) as u16;
                    self.polarity = Polarity::Unknown;
                    self.state = State::TryingSync;
                }
            }
            State::TryingSync => {
                let mut normal = byte;
                let mut inverted = !byte;

                for bit in 0..8 {
                    let sync_normal = self.shift_reg == SYNC;
                    let sync_inverted = self.shift_reg_inv == SYNC;

                    if sync_normal || sync_inverted {
                        let mut shifted = if sync_inverted { inverted } else { normal };
                        self.state = State::GetLength;
                        self.frame[0] = 0xb2;
                        self.frame[1] = 0x4d;
                        self.frame[2] = 0;
                        self.byte_offset = bit;
                        self.polarity = if sync_inverted {
                            Polarity::Inverted
                        } else {
                            Polarity::Normal
                        };

                        for _ in bit..8 {
                            self.frame[2] = (self.frame[2] << 1) | (shifted & 1);
                            shifted >>= 1;
                        }
                        self.pos_cnt = 2;
                        return;
                    }

                    self.shift_reg = (self.shift_reg << 1) | (normal & 1) as u16;
                    self.shift_reg_inv = (self.shift_reg_inv << 1) | (inverted & 1) as u16;
                    normal >>= 1;
                    inverted >>= 1;
                }
            }
            State::GetLength => {
                let value = self.apply_polarity(byte);
                self.shift_in_byte(value);
                if self.frame[2] == 0 || self.frame[2] as usize + 4 > MAX_FRAME {
                    self.reset();
                } else {
                    self.rem_len = self.frame[2] as i16 - 1;
                    self.len = self.frame[2] as u16 + 4;
                    self.state = State::GetData;
                }
            }
            State::GetData => {
                let value = self.apply_polarity(byte);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.state = State::GetCrc;
                    self.rem_len = 2;
                }
            }
            State::GetCrc => {
                let value = self.apply_polarity(byte);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.rem_len = 0;
                    let len = self.len as usize;
                    self.crc_ok = len >= 5 && check_crc(&self.frame[2..len]);
                    self.state = State::Full;
                }
            }
            State::Full => {}
        }
    }

    fn apply_polarity(&self, value: u8) -> u8 {
        if self.polarity == Polarity::Inverted {
            !value
        } else {
            value
        }
    }

    fn shift_in_byte(&mut self, mut value: u8) {
        if self.pos_cnt >= MAX_FRAME {
            self.reset();
            return;
        }

        for _ in 0..self.byte_offset {
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) | (value & 1);
            value >>= 1;
        }

        self.pos_cnt += 1;
        self.rem_len -= 1;

        for _ in self.byte_offset..8 {
            if self.pos_cnt >= MAX_FRAME {
                self.reset();
                return;
            }
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) | (value & 1);
            value >>= 1;
        }
    }

    /// Current parser state.
    pub fn state(&self) -> State {
        self.state
    }

    /// Frame length, including sync and CRC.
    pub fn len(&self) -> u16 {
        self.len
    }

    /// True when the frame length is zero.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when the completed frame has a valid CRC.
    pub fn crc_ok(&self) -> bool {
        self.crc_ok
    }

    /// Detected line polarity.
    pub fn polarity(&self) -> Polarity {
        self.polarity
    }

    /// Completed frame bytes. Only meaningful in [`State::Full`].
    pub fn frame(&self) -> &[u8] {
        let len = (self.len as usize).min(MAX_FRAME);
        &self.frame[..len]
    }

    /// Bytes written so far, including a partial frame.
    pub fn received(&self) -> &[u8] {
        &self.frame[..self.pos_cnt.min(MAX_FRAME)]
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_data::REAL_POLL_FRAME;
    use super::*;
    use std::vec::Vec;

    fn parser_from(bytes: &[u8]) -> Parser {
        let mut parser = Parser::new();
        for &byte in bytes {
            parser.feed(byte);
        }
        parser
    }

    #[test]
    fn reads_real_response() {
        let mut stream = super::super::test_data::real_poll_raw().to_vec();
        // The C parser reads one byte past the CRC before it declares the
        // frame complete. The SSC stream always has that byte.
        stream.push(0);
        let parser = parser_from(&stream);

        assert_eq!(parser.state(), State::Full);
        assert!(parser.crc_ok());
        assert_eq!(parser.len(), 22);
        assert_eq!(parser.frame(), &REAL_POLL_FRAME);
    }

    fn bit_shift(frame: &[u8], offset: u8) -> Vec<u8> {
        let mut bits = std::vec![0u8; offset as usize];
        for &byte in frame {
            for bit in 0..8 {
                bits.push((byte >> bit) & 1);
            }
        }

        let mut out = Vec::new();
        for chunk in bits.chunks(8) {
            let mut byte = 0u8;
            for (bit, &value) in chunk.iter().enumerate() {
                byte |= value << bit;
            }
            out.push(byte);
        }
        out
    }

    #[test]
    fn handles_bit_shifted_stream() {
        let raw = super::super::test_data::real_poll_raw();
        for offset in 1..8 {
            let mut stream = bit_shift(&raw, offset);
            stream.push(0);
            let parser = parser_from(&stream);
            assert_eq!(parser.state(), State::Full, "offset {offset}");
            assert!(parser.crc_ok(), "offset {offset}");
            assert_eq!(parser.frame(), &REAL_POLL_FRAME, "offset {offset}");
        }
    }
}
