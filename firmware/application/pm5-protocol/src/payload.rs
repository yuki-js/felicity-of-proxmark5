//! Fixed payload encoders for the host commands.
//!
//! The application fills these buffers and passes them to
//! [`crate::Frame::response`]. Keeping the wire layout here means the Go host
//! and the firmware tests share one definition.

/// Encodes the `FPGA_INFO` response: IDCODE, USERCODE, status, all u32 LE.
pub fn encode_fpga_info(idcode: u32, usercode: u32, status: u32) -> [u8; 12] {
    let mut out = [0u8; 12];
    out[0..4].copy_from_slice(&idcode.to_le_bytes());
    out[4..8].copy_from_slice(&usercode.to_le_bytes());
    out[8..12].copy_from_slice(&status.to_le_bytes());
    out
}

/// Encodes the `FPGA_SSC_TEST` response: captured u16 LE, remaining u16 LE,
/// then 32 sample bytes.
pub fn encode_fpga_ssc(captured: u16, remaining: u16, sample: &[u8; 32]) -> [u8; 36] {
    let mut out = [0u8; 36];
    out[0..2].copy_from_slice(&captured.to_le_bytes());
    out[2..4].copy_from_slice(&remaining.to_le_bytes());
    out[4..36].copy_from_slice(sample);
    out
}

/// Encodes the `FELICA_EMULATE` response: requests u16 LE, responses u16 LE.
pub fn encode_felica_emulate(requests: u16, responses: u16) -> [u8; 4] {
    let mut out = [0u8; 4];
    out[0..2].copy_from_slice(&requests.to_le_bytes());
    out[2..4].copy_from_slice(&responses.to_le_bytes());
    out
}

/// Encodes the `FELICA_READ` response.
///
/// Layout: status u8, status_flag1 u8, status_flag2 u8, block_count u8,
/// then block_count*16 bytes of data.
pub fn encode_felica_read(
    status: u8,
    status_flag1: u8,
    status_flag2: u8,
    block_count: u8,
    blocks: &[u8],
) -> [u8; 4 + 8 * 16] {
    let mut out = [0u8; 4 + 8 * 16];
    out[0] = status;
    out[1] = status_flag1;
    out[2] = status_flag2;
    let count = (block_count as usize).min(8);
    out[3] = count as u8;
    let data_len = count * 16;
    let copy_len = data_len.min(blocks.len());
    out[4..4 + copy_len].copy_from_slice(&blocks[..copy_len]);
    out
}

/// Encodes the `FELICA_POLL` response.
///
/// Layout: status u8, state u8, len u16 LE, crc_ok u8, raw_len u8,
/// raw[16], IDm[8], PMm[8].
#[allow(clippy::too_many_arguments)]
pub fn encode_felica_poll(
    status: u8,
    state: u8,
    len: u16,
    crc_ok: bool,
    raw_len: u8,
    raw: &[u8; 16],
    idm: &[u8; 8],
    pmm: &[u8; 8],
) -> [u8; 38] {
    let mut out = [0u8; 38];
    out[0] = status;
    out[1] = state;
    out[2..4].copy_from_slice(&len.to_le_bytes());
    out[4] = crc_ok as u8;
    out[5] = raw_len.min(16);
    out[6..22].copy_from_slice(raw);
    out[22..30].copy_from_slice(idm);
    out[30..38].copy_from_slice(pmm);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fpga_info_is_little_endian() {
        let out = encode_fpga_info(0x0123_4567, 0x89ab_cdef, 0x1122_3344);
        assert_eq!(
            out,
            [
                0x67, 0x45, 0x23, 0x01, 0xef, 0xcd, 0xab, 0x89, 0x44, 0x33, 0x22, 0x11
            ]
        );
    }

    #[test]
    fn fpga_ssc_has_the_wire_length() {
        let sample = [0xa5u8; 32];
        let out = encode_fpga_ssc(0x1234, 0x5678, &sample);
        assert_eq!(out.len(), 36);
        assert_eq!(&out[0..2], &[0x34, 0x12]);
        assert_eq!(&out[2..4], &[0x78, 0x56]);
        assert_eq!(&out[4..], &sample);
    }

    #[test]
    fn felica_poll_has_the_wire_length() {
        let raw = [0x11u8; 16];
        let idm = [0x22u8; 8];
        let pmm = [0x33u8; 8];
        let out = encode_felica_poll(0, 5, 22, true, 16, &raw, &idm, &pmm);
        assert_eq!(out.len(), 38);
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 5);
        assert_eq!(&out[2..4], &[22, 0]);
        assert_eq!(out[4], 1);
        assert_eq!(out[5], 16);
        assert_eq!(&out[6..22], &raw);
        assert_eq!(&out[22..30], &idm);
        assert_eq!(&out[30..38], &pmm);
    }
}
