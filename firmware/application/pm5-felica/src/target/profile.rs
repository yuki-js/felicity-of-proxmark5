//! Fixed target card profile and profile lookups.

/// Fixed target card profile: IDm.
///
/// The emulator answers Polling with this IDm and the other target commands
/// only when their IDm field matches. The value is the one used by the
/// `rcs380 emulate` diagnostic.
pub const TARGET_IDM: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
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
    [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f,
    ],
    [
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e,
        0x1f,
    ],
];
/// Deterministic Block Data for [`TARGET_SERVICE_READ_WRITE`].
///
/// Block `n` is filled with `0xa0 + 0x10 * n + i` for byte `i`, so the four
/// Blocks read as `a0 ... af`, `b0 ... bf`, `c0 ... cf`, and `d0 ... df`.
/// The emulator does not implement writes; the Read/Write attribute only
/// describes the profile.
pub const TARGET_READ_WRITE_BLOCKS: [[u8; TARGET_BLOCK_SIZE]; TARGET_READ_WRITE_BLOCK_COUNT] = [
    [
        0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae,
        0xaf,
    ],
    [
        0xb0, 0xb1, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xbb, 0xbc, 0xbd, 0xbe,
        0xbf,
    ],
    [
        0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce,
        0xcf,
    ],
    [
        0xd0, 0xd1, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xdb, 0xdc, 0xdd, 0xde,
        0xdf,
    ],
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
