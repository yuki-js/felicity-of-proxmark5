//! Fixed wire payloads.
//!
//! The host protocol envelope is shared, but each command keeps its own
//! payload layout. These structures and encoders are the only place that
//! knows the byte offsets.

use crate::felica::PollDiagnostics;

/// FPGA information returned by the BSP.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FpgaInfo {
    /// Gowin IDCODE.
    pub idcode: u32,
    /// Gowin USERCODE.
    pub usercode: u32,
    /// Gowin status register.
    pub status: u32,
}

/// One SSC test capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SscSample {
    /// Number of bytes captured.
    pub captured: u16,
    /// Bytes left in the DMA buffer.
    pub remaining: u16,
    /// First 32 bytes of the capture.
    pub sample: [u8; 32],
}

impl Default for SscSample {
    fn default() -> Self {
        Self {
            captured: 0,
            remaining: 0,
            sample: [0xff; 32],
        }
    }
}

/// Returns the system code from a `FELICA_POLL` request payload.
///
/// A missing payload means the wildcard system code `0xFFFF`.
pub fn poll_system_code(payload: &[u8]) -> u16 {
    if payload.len() >= 2 {
        u16::from_le_bytes([payload[0], payload[1]])
    } else {
        0xffff
    }
}

/// Encodes the `FELICA_POLL` response.
pub fn encode_poll_diagnostics(diagnostics: &PollDiagnostics) -> [u8; 38] {
    let mut out = [0u8; 38];
    out[0] = diagnostics.status;
    out[1] = diagnostics.state as u8;
    out[2..4].copy_from_slice(&diagnostics.len.to_le_bytes());
    out[4] = u8::from(diagnostics.crc_ok);
    out[5] = diagnostics.raw_len;
    out[6..22].copy_from_slice(&diagnostics.raw);
    out[22..30].copy_from_slice(&diagnostics.idm);
    out[30..38].copy_from_slice(&diagnostics.pmm);
    out
}

/// Encodes the `FPGA_INFO` response.
pub fn encode_fpga_info(info: &FpgaInfo) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[0..4].copy_from_slice(&info.idcode.to_le_bytes());
    out[4..8].copy_from_slice(&info.usercode.to_le_bytes());
    out[8..12].copy_from_slice(&info.status.to_le_bytes());
    out
}

/// Encodes the `FPGA_SSC_TEST` response.
pub fn encode_ssc_sample(sample: &SscSample) -> [u8; 36] {
    let mut out = [0u8; 36];
    out[0..2].copy_from_slice(&sample.captured.to_le_bytes());
    out[2..4].copy_from_slice(&sample.remaining.to_le_bytes());
    out[4..36].copy_from_slice(&sample.sample);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::felica::State;

    fn diagnostics() -> PollDiagnostics {
        PollDiagnostics {
            status: 0,
            state: State::Full,
            len: 22,
            crc_ok: true,
            raw_len: 16,
            raw: [0xaa; 16],
            idm: [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03],
            pmm: [0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff],
        }
    }

    #[test]
    fn system_code_defaults_to_wildcard() {
        assert_eq!(poll_system_code(&[]), 0xffff);
        assert_eq!(poll_system_code(&[0x12]), 0xffff);
        assert_eq!(poll_system_code(&[0x34, 0x12]), 0x1234);
    }

    #[test]
    fn poll_payload_layout() {
        let encoded = encode_poll_diagnostics(&diagnostics());
        assert_eq!(encoded.len(), 38);
        assert_eq!(encoded[0], 0);
        assert_eq!(encoded[1], State::Full as u8);
        assert_eq!(u16::from_le_bytes([encoded[2], encoded[3]]), 22);
        assert_eq!(encoded[4], 1);
        assert_eq!(encoded[5], 16);
        assert_eq!(&encoded[6..22], &[0xaa; 16]);
        assert_eq!(
            &encoded[22..30],
            &[0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03]
        );
        assert_eq!(
            &encoded[30..38],
            &[0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff]
        );
    }

    #[test]
    fn fpga_info_layout() {
        let encoded = encode_fpga_info(&FpgaInfo {
            idcode: 0x1100381b,
            usercode: 0x00004e9b,
            status: 0x0001f020,
        });
        assert_eq!(
            u32::from_le_bytes([encoded[0], encoded[1], encoded[2], encoded[3]]),
            0x1100381b
        );
        assert_eq!(
            u32::from_le_bytes([encoded[4], encoded[5], encoded[6], encoded[7]]),
            0x00004e9b
        );
        assert_eq!(
            u32::from_le_bytes([encoded[8], encoded[9], encoded[10], encoded[11]]),
            0x0001f020
        );
    }

    #[test]
    fn ssc_layout() {
        let encoded = encode_ssc_sample(&SscSample {
            captured: 4096,
            remaining: 7,
            sample: [0x5a; 32],
        });
        assert_eq!(u16::from_le_bytes([encoded[0], encoded[1]]), 4096);
        assert_eq!(u16::from_le_bytes([encoded[2], encoded[3]]), 7);
        assert_eq!(&encoded[4..36], &[0x5a; 32]);
    }
}
