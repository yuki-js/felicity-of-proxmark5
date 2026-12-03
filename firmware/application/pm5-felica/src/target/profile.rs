//! Fixed target card profile and profile lookups.

use hex_literal::hex;

/// Fixed target card profile: IDm.
///
/// The emulator answers Polling with this IDm and the other target commands
/// only when their IDm field matches. The value is the one used by the
/// `rcs380 emulate` diagnostic.
pub const TARGET_IDM: [u8; 8] = hex!("01 23 45 67 89 ab cd ef");
/// Fixed target card profile: PMm.
///
/// PMm is the IC Code `0x0001` followed by six maximum-response-time bytes.
/// `0xff` sets the largest A, B, and E values in U-MAN 2.3.4, so every
/// non-Polling command has a generous response-time bound.
pub const TARGET_PMM: [u8; 8] = [0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
/// System code of the fixed target card profile.
///
/// This is the test system used by the RC-S380 emulator. It is not a claim
/// that the profile is a real card from that system. The Polling path accepts
/// `0xFF` wildcard bytes and answers a Request Code `0x01` request with this
/// value.
pub const TARGET_SYSTEM_CODE: u16 = 0x0123;
/// Service code for a Random Service with Read Only Access and no
/// authentication (U-MAN Table 3-2, Service Attribute `001011b`).
pub const TARGET_SERVICE_READ_ONLY: u16 = 0x000b;
/// Service code for a Random Service with Read/Write Access and no
/// authentication (U-MAN Table 3-2, Service Attribute `001001b`).
pub const TARGET_SERVICE_READ_WRITE: u16 = 0x0009;
/// Block size of the fixed target card profile.
pub const TARGET_BLOCK_SIZE: usize = 16;
/// Number of Blocks assigned to [`TARGET_SERVICE_READ_ONLY`].
pub const TARGET_READ_ONLY_BLOCK_COUNT: usize = 2;
/// Number of Blocks assigned to [`TARGET_SERVICE_READ_WRITE`].
pub const TARGET_READ_WRITE_BLOCK_COUNT: usize = 4;
/// Deterministic Block Data for [`TARGET_SERVICE_READ_ONLY`].
///
/// Block `n` is filled with `0x10 * n + i` for byte `i`, so the two Blocks
/// read as `00 01 ... 0f` and `10 11 ... 1f`.
pub const TARGET_READ_ONLY_BLOCKS: [[u8; TARGET_BLOCK_SIZE]; TARGET_READ_ONLY_BLOCK_COUNT] = [
    hex!("00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f"),
    hex!("10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f"),
];
/// Deterministic Block Data for [`TARGET_SERVICE_READ_WRITE`].
///
/// Block `n` is filled with `0xa0 + 0x10 * n + i` for byte `i`, so the four
/// Blocks read as `a0 ... af`, `b0 ... bf`, `c0 ... cf`, and `d0 ... df`.
/// The emulator does not implement writes; the Read/Write attribute only
/// describes the profile.
pub const TARGET_READ_WRITE_BLOCKS: [[u8; TARGET_BLOCK_SIZE]; TARGET_READ_WRITE_BLOCK_COUNT] = [
    hex!("a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af"),
    hex!("b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf"),
    hex!("c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf"),
    hex!("d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df"),
];
/// Current Mode reported by Request Response. The emulator stays in Mode0.
pub const TARGET_MODE: u8 = 0x00;
/// Key Version reported for an existing Node. U-MAN 4.4.3 only requires a
/// version value; the profile has no keys, so any non-`ffff` value works.
pub const TARGET_NODE_KEY_VERSION: u16 = 0x0001;
/// Key Version that means "the specified Node does not exist" (U-MAN 4.4.3).
pub const TARGET_NO_KEY_VERSION: u16 = 0xffff;

/// Returns true when the addressed IDm belongs to the fixed target profile.
pub(super) fn idm_matches(payload: &[u8]) -> bool {
    payload.len() >= 9 && payload[1..9] == TARGET_IDM
}

/// Returns the Block Data table for a service code in the profile.
pub(super) fn blocks(service_code: u16) -> Option<&'static [[u8; TARGET_BLOCK_SIZE]]> {
    match service_code {
        TARGET_SERVICE_READ_ONLY => Some(&TARGET_READ_ONLY_BLOCKS),
        TARGET_SERVICE_READ_WRITE => Some(&TARGET_READ_WRITE_BLOCKS),
        _ => None,
    }
}
