//! Streaming FeliCa frame parser.
//!
//! The SSC delivers demodulated bytes LSB first. The parser finds the sync at
//! a bit offset inside the stream, in either polarity, and keeps the frame for
//! the polling diagnostics.

use crate::crc::crc16_xmodem;
use crate::frame::{MAX_FRAME, SYNC};

/// Parser state. The numeric values are part of the host diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    /// Waiting for a non-zero sample.
    Unsynced = 0,
    /// Looking for the 16-bit sync.
    TryingSync = 1,
    /// Reading the length byte.
    GetLength = 2,
    /// Reading the command and data bytes.
    GetData = 3,
    /// Reading the two CRC bytes.
    GetCrc = 4,
    /// A complete frame is in the buffer.
    Full = 5,
}

impl State {
    /// Returns the numeric state used by the host diagnostics.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Polarity {
    Unknown,
    Normal,
    Inverted,
}

/// Streaming FeliCa frame parser.
pub struct FelicaParser {
    state: State,
    shift_reg: u16,
    shift_reg_inv: u16,
    pos_cnt: usize,
    crc_ok: bool,
    rem_len: i32,
    len: u16,
    byte_offset: u8,
    polarity: Polarity,
    frame: [u8; MAX_FRAME],
}

impl Default for FelicaParser {
    fn default() -> Self {
        Self::new()
    }
}

impl FelicaParser {
    /// Creates a parser in the unsynchronised state.
    pub const fn new() -> Self {
        Self {
            state: State::Unsynced,
            shift_reg: 0,
            shift_reg_inv: 0,
            pos_cnt: 0,
            crc_ok: false,
            rem_len: 0,
            len: 0,
            byte_offset: 0,
            polarity: Polarity::Unknown,
            frame: [0; MAX_FRAME],
        }
    }

    /// Resets the parser to the unsynchronised state.
    pub fn reset(&mut self) {
        self.state = State::Unsynced;
        self.shift_reg = 0;
        self.shift_reg_inv = 0;
        self.pos_cnt = 0;
        self.crc_ok = false;
        self.rem_len = 0;
        self.len = 0;
        self.byte_offset = 0;
        self.polarity = Polarity::Unknown;
    }

    /// Current parser state.
    pub const fn state(&self) -> State {
        self.state
    }

    /// Frame length from the length byte plus 4, or 0.
    pub const fn len(&self) -> u16 {
        self.len
    }

    /// True when no length byte has been received yet.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when the CRC of the last complete frame checked out.
    pub const fn crc_ok(&self) -> bool {
        self.crc_ok
    }

    /// Number of frame bytes written so far.
    pub const fn pos_cnt(&self) -> usize {
        self.pos_cnt
    }

    /// The frame buffer. Only the first [`Self::pos_cnt`] bytes are meaningful.
    pub fn frame(&self) -> &[u8] {
        &self.frame
    }

    /// Feeds one raw SSC byte.
    pub fn feed(&mut self, mut value: u8) {
        match self.state {
            State::Unsynced => {
                if value > 0 {
                    let reflected = value.reverse_bits();
                    self.shift_reg = reflected as u16;
                    self.shift_reg_inv = !reflected as u16;
                    self.polarity = Polarity::Unknown;
                    self.state = State::TryingSync;
                }
            }
            State::TryingSync => {
                let mut normal = value;
                let mut inverted = !value;

                for i in 0..8 {
                    let sync_normal = self.shift_reg == SYNC;
                    let sync_inverted = self.shift_reg_inv == SYNC;

                    if sync_normal || sync_inverted {
                        let mut shifted = if sync_inverted { inverted } else { normal };
                        self.state = State::GetLength;
                        self.frame[0] = 0xb2;
                        self.frame[1] = 0x4d;
                        self.frame[2] = 0;
                        self.byte_offset = i;
                        self.polarity = if sync_inverted {
                            Polarity::Inverted
                        } else {
                            Polarity::Normal
                        };
                        for _ in i..8 {
                            self.frame[2] = (self.frame[2] << 1) + (shifted & 1);
                            shifted >>= 1;
                        }
                        self.pos_cnt = 2;
                        return;
                    }

                    self.shift_reg = (self.shift_reg << 1) + (normal & 1) as u16;
                    self.shift_reg_inv = (self.shift_reg_inv << 1) + (inverted & 1) as u16;
                    normal >>= 1;
                    inverted >>= 1;
                }
            }
            State::GetLength => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                let length = self.frame[2];
                if length == 0 || length as usize + 4 > MAX_FRAME {
                    self.reset();
                    return;
                }
                self.rem_len = length as i32 - 1;
                self.len = length as u16 + 4;
                self.state = State::GetData;
            }
            State::GetData => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.state = State::GetCrc;
                    self.rem_len = 2;
                }
            }
            State::GetCrc => {
                value = self.apply_polarity(value);
                self.shift_in_byte(value);
                if self.rem_len <= 0 {
                    self.rem_len = 0;
                    self.crc_ok =
                        self.len >= 5 && crc16_xmodem(&self.frame[2..self.len as usize]) == 0;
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
        for _ in 0..self.byte_offset {
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) + (value & 1);
            value >>= 1;
        }
        self.pos_cnt += 1;
        self.rem_len -= 1;
        for _ in self.byte_offset..8 {
            self.frame[self.pos_cnt] = (self.frame[self.pos_cnt] << 1) + (value & 1);
            value >>= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn parser_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..=4096)) {
            let mut parser = FelicaParser::new();
            for &byte in &bytes {
                parser.feed(byte);
            }
        }
    }
}
