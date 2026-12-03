//! DES/2-key 3DES primitives and FeliCa DES secure messaging helpers.
//!
//! This module implements only what the FeliCa DES target path needs:
//! single DES blocks, 2-key 3DES EDE, DES-CBC with zero IV, the FeliCa DES
//! packet MAC, service-key derivation, and the Authentication1/2 challenge
//! context. It is `no_std`, uses fixed-size buffers, and contains no `unsafe`
//! code.

/// DES block size in bytes.
pub const DES_BLOCK_SIZE: usize = 8;
/// FeliCa DES MAC size in bytes.
pub const DES_MAC_SIZE: usize = 8;

/// Computes a DES packet MAC.
///
/// `payload` must be a multiple of 8 bytes. The pre-image is
/// `[len, code, 0, 0, 0, 0, 0, 0]` where `len = 2 + payload.len() + 8`, then
/// each 8-byte payload block is encrypted with single DES keyed by the
/// previous MAC value.
pub fn calculate_command_mac_des(
    command_code: u8,
    payload: &[u8],
) -> Result<[u8; DES_BLOCK_SIZE], &'static str> {
    if !payload.len().is_multiple_of(DES_BLOCK_SIZE) {
        return Err("secure command payload must be multiple of 8 bytes");
    }
    let total_length = 2 + payload.len() + DES_MAC_SIZE;
    if total_length > u8::MAX as usize {
        return Err("secure command payload exceeds maximum frame length");
    }
    let mut mac = [0u8; DES_BLOCK_SIZE];
    mac[0] = total_length as u8;
    mac[1] = command_code;
    let mut offset = 0;
    while offset < payload.len() {
        let mut block = [0u8; DES_BLOCK_SIZE];
        block.copy_from_slice(&payload[offset..offset + DES_BLOCK_SIZE]);
        mac = encrypt_des_block(&mac, &block);
        offset += DES_BLOCK_SIZE;
    }
    Ok(mac)
}

/// Verifies a FeliCa DES packet MAC in constant time.
///
/// The full 8-byte recovered pre-image is compared, including the reserved
/// zero bytes, so a forgery cannot trade MAC strength for a shorter check.
pub fn check_packet_mac_des(data: &[u8], expected_response_code: u8) -> bool {
    if !data.len().is_multiple_of(DES_BLOCK_SIZE) || data.len() < DES_BLOCK_SIZE + DES_MAC_SIZE {
        return false;
    }
    let (payload, mac) = data.split_at(data.len() - DES_MAC_SIZE);
    if payload.is_empty() {
        return false;
    }
    let mut current = [0u8; DES_MAC_SIZE];
    current.copy_from_slice(mac);
    let mut index = payload.len();
    while index >= DES_BLOCK_SIZE {
        index -= DES_BLOCK_SIZE;
        let mut block = [0u8; DES_BLOCK_SIZE];
        block.copy_from_slice(&payload[index..index + DES_BLOCK_SIZE]);
        current = decrypt_des_block(&current, &block);
        if index == 0 {
            break;
        }
    }

    let mut expected = [0u8; DES_MAC_SIZE];
    expected[0] = (data.len() + 2) as u8;
    expected[1] = expected_response_code;
    ct_eq(&current, &expected)
}

/// Encrypts one DES block.
pub fn encrypt_des_block(data: &[u8; 8], key: &[u8; 8]) -> [u8; 8] {
    des_block(data, key, false)
}

/// Decrypts one DES block.
pub fn decrypt_des_block(data: &[u8; 8], key: &[u8; 8]) -> [u8; 8] {
    des_block(data, key, true)
}

/// Encrypts one 2-key 3DES EDE block (K1, K2, K1).
pub fn encrypt_3des_block(data: &[u8; 8], key1: &[u8; 8], key2: &[u8; 8]) -> [u8; 8] {
    let step1 = encrypt_des_block(data, key1);
    let step2 = decrypt_des_block(&step1, key2);
    encrypt_des_block(&step2, key1)
}

/// Decrypts one 2-key 3DES EDE block (K1, K2, K1).
pub fn decrypt_3des_block(data: &[u8; 8], key1: &[u8; 8], key2: &[u8; 8]) -> [u8; 8] {
    let step1 = decrypt_des_block(data, key1);
    let step2 = encrypt_des_block(&step1, key2);
    decrypt_des_block(&step2, key1)
}

/// Encrypts data with DES-CBC and a zero IV.
///
/// `data` must be a multiple of 8 bytes. The output is written to `out` and
/// the number of bytes written is returned.
pub fn encrypt_des_cbc_zero_iv_into(
    data: &[u8],
    key: &[u8; 8],
    out: &mut [u8],
) -> Result<usize, &'static str> {
    if !data.len().is_multiple_of(DES_BLOCK_SIZE) {
        return Err("secure command payload length must be multiple of 8 bytes");
    }
    if out.len() < data.len() {
        return Err("output buffer too short");
    }
    let mut prev = [0u8; DES_BLOCK_SIZE];
    let mut offset = 0;
    while offset < data.len() {
        let mut block = [0u8; DES_BLOCK_SIZE];
        for i in 0..DES_BLOCK_SIZE {
            block[i] = data[offset + i] ^ prev[i];
        }
        let enc = encrypt_des_block(&block, key);
        out[offset..offset + DES_BLOCK_SIZE].copy_from_slice(&enc);
        prev = enc;
        offset += DES_BLOCK_SIZE;
    }
    Ok(data.len())
}

/// Decrypts data with DES-CBC and a zero IV.
///
/// `data` must be a multiple of 8 bytes. The output is written to `out` and
/// the number of bytes written is returned.
pub fn decrypt_des_cbc_zero_iv_into(
    data: &[u8],
    key: &[u8; 8],
    out: &mut [u8],
) -> Result<usize, &'static str> {
    if !data.len().is_multiple_of(DES_BLOCK_SIZE) {
        return Err("authentication2 response length must be multiple of 8 bytes");
    }
    if out.len() < data.len() {
        return Err("output buffer too short");
    }
    let mut prev = [0u8; DES_BLOCK_SIZE];
    let mut offset = 0;
    while offset < data.len() {
        let mut block = [0u8; DES_BLOCK_SIZE];
        block.copy_from_slice(&data[offset..offset + DES_BLOCK_SIZE]);
        let dec = decrypt_des_block(&block, key);
        for i in 0..DES_BLOCK_SIZE {
            out[offset + i] = dec[i] ^ prev[i];
        }
        prev = block;
        offset += DES_BLOCK_SIZE;
    }
    Ok(data.len())
}

/// Pads `data` to a DES block boundary with PKCS#7 padding.
///
/// If `data` is already a multiple of 8 bytes, no padding is added. This
/// matches the behavior used by felica-rs and is accepted by the FeliCa DES
/// secure messaging format.
pub fn pad_to_des_block_size_pkcs7(data: &[u8], out: &mut [u8]) -> Result<usize, &'static str> {
    let remainder = data.len() % DES_BLOCK_SIZE;
    let pad_len = if remainder == 0 {
        0
    } else {
        DES_BLOCK_SIZE - remainder
    };
    let total = data.len() + pad_len;
    if out.len() < total {
        return Err("output buffer too short");
    }
    out[..data.len()].copy_from_slice(data);
    for byte in &mut out[data.len()..total] {
        *byte = pad_len as u8;
    }
    Ok(total)
}

/// Derives DES group and user service keys.
///
/// Starting at `system_key`, each area key and then each service key is folded
/// with single DES encryption: `current = DES_{key}(current)`.
pub fn generate_service_keys_des(
    system_key: &[u8; 8],
    area_keys: &[[u8; 8]],
    service_keys: &[[u8; 8]],
) -> ([u8; 8], [u8; 8]) {
    let mut current_key = *system_key;
    for key in area_keys {
        current_key = encrypt_des_block(&current_key, key);
    }
    let group_service_key = current_key;
    for key in service_keys {
        current_key = encrypt_des_block(&current_key, key);
    }
    let user_service_key = current_key;
    (group_service_key, user_service_key)
}

/// Authentication1/2 DES challenge context.
#[derive(Clone)]
pub struct AuthenticationContext {
    l: [u8; 8],
    alpha: [u8; 8],
    beta: [u8; 8],
}

impl AuthenticationContext {
    /// Builds the context from IDm and derived service keys.
    pub fn new(idm: &[u8; 8], group_service_key: &[u8; 8], user_service_key: &[u8; 8]) -> Self {
        let mut l = [0u8; 8];
        for i in 0..8 {
            l[i] = group_service_key[i] ^ idm[i];
        }
        let alpha = encrypt_des_block(user_service_key, &l);
        let beta = encrypt_des_block(&l, &alpha);
        Self { l, alpha, beta }
    }

    /// Decrypts challenge1A to random1.
    pub fn decrypt_challenge1a(&self, challenge_1a: &[u8; 8]) -> [u8; 8] {
        decrypt_3des_block(challenge_1a, &self.alpha, &self.l)
    }

    /// Encrypts random1 as challenge1B.
    pub fn encrypt_challenge1b(&self, random_1: &[u8; 8]) -> [u8; 8] {
        encrypt_3des_block(random_1, &self.l, &self.beta)
    }

    /// Encrypts random2 as challenge2A.
    pub fn encrypt_challenge2a(&self, random_2: &[u8; 8]) -> [u8; 8] {
        encrypt_3des_block(random_2, &self.l, &self.beta)
    }

    /// Decrypts challenge2B to random2.
    pub fn decrypt_challenge2b(&self, challenge_2b: &[u8; 8]) -> [u8; 8] {
        decrypt_3des_block(challenge_2b, &self.alpha, &self.l)
    }
}

fn ct_eq(a: &[u8; 8], b: &[u8; 8]) -> bool {
    let mut diff = 0u8;
    for i in 0..8 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn des_block(data: &[u8; 8], key: &[u8; 8], decrypt: bool) -> [u8; 8] {
    let subkeys = subkeys(key);
    let block = permute64(u64::from_be_bytes(*data), &IP);
    let mut l = (block >> 32) as u32;
    let mut r = block as u32;

    for round in 0..16 {
        let sk = if decrypt {
            subkeys[15 - round]
        } else {
            subkeys[round]
        };
        let f = feistel(r, sk);
        let new_r = l ^ f;
        l = r;
        r = new_r;
    }

    let preoutput = ((r as u64) << 32) | (l as u64);
    permute64(preoutput, &FP).to_be_bytes()
}

fn subkeys(key: &[u8; 8]) -> [u64; 16] {
    let k = permute_bits(u64::from_be_bytes(*key), 64, &PC1, 56);
    let mut c = ((k >> 28) as u32) & 0x0FFF_FFFF;
    let mut d = (k as u32) & 0x0FFF_FFFF;
    let mut keys = [0u64; 16];
    for i in 0..16 {
        let shift = SHIFTS[i];
        c = rotl28(c, shift);
        d = rotl28(d, shift);
        let cd = ((c as u64) << 28) | (d as u64);
        keys[i] = permute_bits(cd, 56, &PC2, 48);
    }
    keys
}

#[inline(always)]
fn rotl28(value: u32, shift: u32) -> u32 {
    let v = value & 0x0FFF_FFFF;
    ((v << shift) | (v >> (28 - shift))) & 0x0FFF_FFFF
}

fn feistel(r: u32, subkey: u64) -> u32 {
    let e = expand(r);
    let x = e ^ subkey;
    let mut s_out: u32 = 0;
    for i in 0..8 {
        let shift = 42 - 6 * i;
        let chunk = ((x >> shift) & 0x3F) as usize;
        let row = ((chunk >> 4) & 0x02) | (chunk & 0x01);
        let col = (chunk >> 1) & 0x0F;
        let val = SBOX[i][row * 16 + col] as u32;
        s_out = (s_out << 4) | val;
    }
    permute32(s_out, &P)
}

fn expand(r: u32) -> u64 {
    let mut out: u64 = 0;
    for (i, &pos) in E.iter().enumerate() {
        let bit = ((r >> (32 - pos)) & 1) as u64;
        out |= bit << (47 - i);
    }
    out
}

fn permute_bits(val: u64, in_bits: usize, table: &[u8], out_bits: usize) -> u64 {
    let mut out: u64 = 0;
    for (i, &pos) in table.iter().enumerate() {
        let bit = (val >> (in_bits - pos as usize)) & 1;
        out |= bit << (out_bits - 1 - i);
    }
    out
}

fn permute64(val: u64, table: &[u8; 64]) -> u64 {
    permute_bits(val, 64, table, 64)
}

fn permute32(val: u32, table: &[u8; 32]) -> u32 {
    permute_bits(val as u64, 32, table, 32) as u32
}

const IP: [u8; 64] = [
    58, 50, 42, 34, 26, 18, 10, 2,
    60, 52, 44, 36, 28, 20, 12, 4,
    62, 54, 46, 38, 30, 22, 14, 6,
    64, 56, 48, 40, 32, 24, 16, 8,
    57, 49, 41, 33, 25, 17, 9, 1,
    59, 51, 43, 35, 27, 19, 11, 3,
    61, 53, 45, 37, 29, 21, 13, 5,
    63, 55, 47, 39, 31, 23, 15, 7,
];

const FP: [u8; 64] = [
    40, 8, 48, 16, 56, 24, 64, 32,
    39, 7, 47, 15, 55, 23, 63, 31,
    38, 6, 46, 14, 54, 22, 62, 30,
    37, 5, 45, 13, 53, 21, 61, 29,
    36, 4, 44, 12, 52, 20, 60, 28,
    35, 3, 43, 11, 51, 19, 59, 27,
    34, 2, 42, 10, 50, 18, 58, 26,
    33, 1, 41, 9, 49, 17, 57, 25,
];

const E: [u8; 48] = [
    32, 1, 2, 3, 4, 5,
    4, 5, 6, 7, 8, 9,
    8, 9, 10, 11, 12, 13,
    12, 13, 14, 15, 16, 17,
    16, 17, 18, 19, 20, 21,
    20, 21, 22, 23, 24, 25,
    24, 25, 26, 27, 28, 29,
    28, 29, 30, 31, 32, 1,
];

const P: [u8; 32] = [
    16, 7, 20, 21,
    29, 12, 28, 17,
    1, 15, 23, 26,
    5, 18, 31, 10,
    2, 8, 24, 14,
    32, 27, 3, 9,
    19, 13, 30, 6,
    22, 11, 4, 25,
];

const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9,
    1, 58, 50, 42, 34, 26, 18,
    10, 2, 59, 51, 43, 35, 27,
    19, 11, 3, 60, 52, 44, 36,
    63, 55, 47, 39, 31, 23, 15,
    7, 62, 54, 46, 38, 30, 22,
    14, 6, 61, 53, 45, 37, 29,
    21, 13, 5, 28, 20, 12, 4,
];

const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5,
    3, 28, 15, 6, 21, 10,
    23, 19, 12, 4, 26, 8,
    16, 7, 27, 20, 13, 2,
    41, 52, 31, 37, 47, 55,
    30, 40, 51, 45, 33, 48,
    44, 49, 39, 56, 34, 53,
    46, 42, 50, 36, 29, 32,
];

const SHIFTS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

#[allow(clippy::unreadable_literal)]
const SBOX: [[u8; 64]; 8] = [
    [
        14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7,
        0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5, 3, 8,
        4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0,
        15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14, 10, 0, 6, 13,
    ],
    [
        15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10,
        3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9, 11, 5,
        0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15,
        13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9,
    ],
    [
        10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8,
        13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11, 15, 1,
        13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7,
        1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12,
    ],
    [
        7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15,
        13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10, 14, 9,
        10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4,
        3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14,
    ],
    [
        2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9,
        14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9, 8, 6,
        4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14,
        11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9, 10, 4, 5, 3,
    ],
    [
        12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11,
        10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11, 3, 8,
        9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6,
        4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7, 6, 0, 8, 13,
    ],
    [
        4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1,
        13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15, 8, 6,
        1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2,
        6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15, 14, 2, 3, 12,
    ],
    [
        13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7,
        1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14, 9, 2,
        7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8,
        2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0, 3, 5, 6, 11,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn des_known_vector() {
        // NIST standard vector
        let key = hex!("133457799BBCDFF1");
        let plain = hex!("0123456789ABCDEF");
        let cipher = hex!("85E813540F0AB405");
        assert_eq!(encrypt_des_block(&plain, &key), cipher);
        assert_eq!(decrypt_des_block(&cipher, &key), plain);
    }

    #[test]
    fn des_cbc_zero_iv_round_trip() {
        let key = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF];
        let data = [0x10u8; 16];
        let mut enc = [0u8; 16];
        let mut dec = [0u8; 16];
        encrypt_des_cbc_zero_iv_into(&data, &key, &mut enc).unwrap();
        decrypt_des_cbc_zero_iv_into(&enc, &key, &mut dec).unwrap();
        assert_eq!(dec, data);
    }

    #[test]
    fn triple_des_ede2_known_vector() {
        let key1 = hex!("0123456789ABCDEF");
        let key2 = hex!("23456789ABCDEF01");
        let plain = hex!("0000000000000000");
        let cipher = hex!("86E965BD1EC44461");
        assert_eq!(encrypt_3des_block(&plain, &key1, &key2), cipher);
        let d1 = decrypt_des_block(&cipher, &key1);
        let d2 = encrypt_des_block(&d1, &key2);
        let dec = decrypt_des_block(&d2, &key1);
        if dec != plain { panic!("d1={:02x?} d2={:02x?} dec={:02x?}", d1, d2, dec); }
    }

    #[test]
    fn mac_round_trip() {
        let payload = [0x11u8; 8];
        let mac = calculate_command_mac_des(0x21, &payload).unwrap();
        let mut data = payload.to_vec();
        data.extend_from_slice(&mac);
        assert!(check_packet_mac_des(&data, 0x21));
        assert!(!check_packet_mac_des(&data, 0x22));
    }

    #[test]
    fn service_key_derivation() {
        let sys = [0u8; 8];
        let area = [1u8; 8];
        let svc = [2u8; 8];
        let (group, user) = generate_service_keys_des(&sys, &[area], &[svc]);
        let expected_group = encrypt_des_block(&sys, &area);
        let expected_user = encrypt_des_block(&expected_group, &svc);
        assert_eq!(group, expected_group);
        assert_eq!(user, expected_user);
    }

    use hex_literal::hex;
}

