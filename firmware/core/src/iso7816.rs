//! ISO 7816-4 short APDU encoding and decoding.
//!
//! This is pure byte logic. ISO14443B cards use the same short APDU format
//! after ATTRIB, so the type lives here instead of in the ISO14443B module.
//! Extended-length APDUs are not supported yet.

/// APDU encoding errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApduError {
    /// Fewer than four header bytes.
    TooShort,
    /// The command data does not fit in one short APDU.
    DataTooLong,
    /// The output buffer is smaller than the encoded APDU.
    BufferTooSmall,
    /// The length bytes do not form a valid short APDU.
    Invalid,
}

/// One short APDU.
///
/// `le` uses the ISO 7816-4 convention: `Some(0)` means 256 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Apdu<'a> {
    /// Class byte.
    pub cla: u8,
    /// Instruction byte.
    pub ins: u8,
    /// Parameter 1.
    pub p1: u8,
    /// Parameter 2.
    pub p2: u8,
    /// Command data (0 to 255 bytes).
    pub data: &'a [u8],
    /// Expected response length, if present.
    pub le: Option<u8>,
}

impl<'a> Apdu<'a> {
    /// Encodes the APDU into `out` and returns the encoded length.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, ApduError> {
        if self.data.len() > 255 {
            return Err(ApduError::DataTooLong);
        }

        let has_lc = !self.data.is_empty();
        let len = 4
            + if has_lc { 1 + self.data.len() } else { 0 }
            + if self.le.is_some() { 1 } else { 0 };
        if out.len() < len {
            return Err(ApduError::BufferTooSmall);
        }

        out[0] = self.cla;
        out[1] = self.ins;
        out[2] = self.p1;
        out[3] = self.p2;
        let mut pos = 4;

        if has_lc {
            out[pos] = self.data.len() as u8;
            pos += 1;
            out[pos..pos + self.data.len()].copy_from_slice(self.data);
            pos += self.data.len();
        }

        if let Some(le) = self.le {
            out[pos] = le;
            pos += 1;
        }

        Ok(pos)
    }

    /// Decodes one short APDU. The data slice borrows from `data`.
    pub fn decode(data: &'a [u8]) -> Result<Self, ApduError> {
        if data.len() < 4 {
            return Err(ApduError::TooShort);
        }

        let cla = data[0];
        let ins = data[1];
        let p1 = data[2];
        let p2 = data[3];

        if data.len() == 4 {
            return Ok(Self {
                cla,
                ins,
                p1,
                p2,
                data: &[],
                le: None,
            });
        }

        let lc = data[4] as usize;
        if data.len() == 5 {
            return Ok(Self {
                cla,
                ins,
                p1,
                p2,
                data: &[],
                le: Some(data[4]),
            });
        }

        if data.len() == 5 + lc {
            return Ok(Self {
                cla,
                ins,
                p1,
                p2,
                data: &data[5..5 + lc],
                le: None,
            });
        }

        if data.len() == 6 + lc {
            return Ok(Self {
                cla,
                ins,
                p1,
                p2,
                data: &data[5..5 + lc],
                le: Some(data[5 + lc]),
            });
        }

        Err(ApduError::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_case_1() {
        let apdu = Apdu {
            cla: 0x00,
            ins: 0xa4,
            p1: 0x04,
            p2: 0x00,
            data: &[],
            le: None,
        };
        let mut out = [0u8; 8];
        let len = apdu.encode(&mut out).unwrap();
        assert_eq!(&out[..len], &[0x00, 0xa4, 0x04, 0x00]);
    }

    #[test]
    fn encodes_case_2() {
        let apdu = Apdu {
            cla: 0x00,
            ins: 0xa4,
            p1: 0x04,
            p2: 0x00,
            data: &[],
            le: Some(0x10),
        };
        let mut out = [0u8; 8];
        let len = apdu.encode(&mut out).unwrap();
        assert_eq!(&out[..len], &[0x00, 0xa4, 0x04, 0x00, 0x10]);
    }

    #[test]
    fn encodes_case_3() {
        let apdu = Apdu {
            cla: 0x00,
            ins: 0xa4,
            p1: 0x04,
            p2: 0x00,
            data: &[0x3f, 0x00],
            le: None,
        };
        let mut out = [0u8; 8];
        let len = apdu.encode(&mut out).unwrap();
        assert_eq!(&out[..len], &[0x00, 0xa4, 0x04, 0x00, 0x02, 0x3f, 0x00]);
    }

    #[test]
    fn encodes_case_4() {
        let apdu = Apdu {
            cla: 0x00,
            ins: 0xa4,
            p1: 0x04,
            p2: 0x00,
            data: &[0x3f, 0x00],
            le: Some(0x10),
        };
        let mut out = [0u8; 8];
        let len = apdu.encode(&mut out).unwrap();
        assert_eq!(
            &out[..len],
            &[0x00, 0xa4, 0x04, 0x00, 0x02, 0x3f, 0x00, 0x10]
        );
    }

    #[test]
    fn round_trips_all_cases() {
        let cases: &[&[u8]] = &[
            &[0x00, 0xa4, 0x04, 0x00],
            &[0x00, 0xa4, 0x04, 0x00, 0x00],
            &[0x00, 0xa4, 0x04, 0x00, 0x02, 0x3f, 0x00],
            &[0x00, 0xa4, 0x04, 0x00, 0x02, 0x3f, 0x00, 0x10],
        ];

        for &bytes in cases {
            let apdu = Apdu::decode(bytes).unwrap();
            let mut out = [0u8; 8];
            let len = apdu.encode(&mut out).unwrap();
            assert_eq!(&out[..len], bytes);
        }
    }

    #[test]
    fn rejects_invalid_lengths() {
        assert_eq!(Apdu::decode(&[0x00, 0x01]), Err(ApduError::TooShort));
        assert_eq!(
            Apdu::decode(&[0x00, 0x01, 0x02, 0x03, 0x02, 0x00]),
            Err(ApduError::Invalid)
        );
    }

    #[test]
    fn rejects_long_data() {
        let data = [0u8; 256];
        let apdu = Apdu {
            cla: 0,
            ins: 0,
            p1: 0,
            p2: 0,
            data: &data,
            le: None,
        };
        let mut out = [0u8; 300];
        assert_eq!(apdu.encode(&mut out), Err(ApduError::DataTooLong));
    }
}
