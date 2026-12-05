//! FeliCa DES/3DES operations for mutual authentication and secure messaging.
//!
//! This module uses the `des` crate for block-cipher primitives and keeps the
//! FeliCa-specific framing/derivation logic in Rust.

use des::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use des::{Des, TdesEde2};

pub type DesKey = [u8; 8];
pub type DesBlock = [u8; 8];

pub fn des_encrypt_block(key: &DesKey, block: &DesBlock) -> DesBlock {
    let cipher = Des::new_from_slice(key).expect("DES key size");
    let mut b = GenericArray::clone_from_slice(block);
    cipher.encrypt_block(&mut b);
    let mut out = [0u8; 8];
    out.copy_from_slice(&b);
    out
}

pub fn des_decrypt_block(key: &DesKey, block: &DesBlock) -> DesBlock {
    let cipher = Des::new_from_slice(key).expect("DES key size");
    let mut b = GenericArray::clone_from_slice(block);
    cipher.decrypt_block(&mut b);
    let mut out = [0u8; 8];
    out.copy_from_slice(&b);
    out
}

pub fn tdes2_encrypt_block(k1: &DesKey, k2: &DesKey, block: &DesBlock) -> DesBlock {
    let mut key = [0u8; 16];
    key[..8].copy_from_slice(k1);
    key[8..].copy_from_slice(k2);
    let cipher = TdesEde2::new_from_slice(&key).expect("3DES key size");
    let mut b = GenericArray::clone_from_slice(block);
    cipher.encrypt_block(&mut b);
    let mut out = [0u8; 8];
    out.copy_from_slice(&b);
    out
}

pub fn tdes2_decrypt_block(k1: &DesKey, k2: &DesKey, block: &DesBlock) -> DesBlock {
    let mut key = [0u8; 16];
    key[..8].copy_from_slice(k1);
    key[8..].copy_from_slice(k2);
    let cipher = TdesEde2::new_from_slice(&key).expect("3DES key size");
    let mut b = GenericArray::clone_from_slice(block);
    cipher.decrypt_block(&mut b);
    let mut out = [0u8; 8];
    out.copy_from_slice(&b);
    out
}

pub fn xor8(a: &DesBlock, b: &DesBlock) -> DesBlock {
    let mut out = [0u8; 8];
    let mut i = 0;
    while i < 8 {
        out[i] = a[i] ^ b[i];
        i += 1;
    }
    out
}

pub fn derive_group_key(system_key: &DesKey, area_keys: &[DesKey]) -> DesKey {
    let mut g = *system_key;
    for key in area_keys {
        g = des_encrypt_block(key, &g);
    }
    g
}

pub fn derive_user_key(group_key: &DesKey, service_keys: &[DesKey]) -> DesKey {
    let mut u = *group_key;
    for key in service_keys {
        u = des_encrypt_block(key, &u);
    }
    u
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesAuthContext {
    pub alpha: DesKey,
    pub beta: DesKey,
    pub l: DesKey,
}

impl DesAuthContext {
    pub fn new(idm: &[u8; 8], group_key: &DesKey, user_key: &DesKey) -> Self {
        let l = xor8(group_key, idm);
        let alpha = des_encrypt_block(&l, user_key);
        let beta = des_encrypt_block(&alpha, &l);
        Self { alpha, beta, l }
    }

    #[allow(dead_code)]
    pub fn encrypt_c1a(&self, random1: &DesBlock) -> DesBlock {
        tdes2_encrypt_block(&self.alpha, &self.l, random1)
    }
    pub fn decrypt_c1a(&self, c1a: &DesBlock) -> DesBlock {
        tdes2_decrypt_block(&self.alpha, &self.l, c1a)
    }
    pub fn encrypt_c1b(&self, random1: &DesBlock) -> DesBlock {
        tdes2_encrypt_block(&self.l, &self.beta, random1)
    }
    #[allow(dead_code)]
    pub fn decrypt_c1b(&self, c1b: &DesBlock) -> DesBlock {
        tdes2_decrypt_block(&self.l, &self.beta, c1b)
    }
    pub fn encrypt_c2a(&self, random2: &DesBlock) -> DesBlock {
        tdes2_encrypt_block(&self.l, &self.beta, random2)
    }
    #[allow(dead_code)]
    pub fn decrypt_c2a(&self, c2a: &DesBlock) -> DesBlock {
        tdes2_decrypt_block(&self.l, &self.beta, c2a)
    }
    #[allow(dead_code)]
    pub fn encrypt_c2b(&self, random2: &DesBlock) -> DesBlock {
        tdes2_encrypt_block(&self.alpha, &self.l, random2)
    }
    pub fn decrypt_c2b(&self, c2b: &DesBlock) -> DesBlock {
        tdes2_decrypt_block(&self.alpha, &self.l, c2b)
    }
}

pub fn des_cbc_encrypt(key: &DesKey, iv: &DesBlock, plain: &[u8], out: &mut [u8]) -> Option<usize> {
    if plain.len() % 8 != 0 || out.len() < plain.len() {
        return None;
    }
    let mut prev = *iv;
    let mut i = 0;
    while i < plain.len() {
        let mut block = [0u8; 8];
        block.copy_from_slice(&plain[i..i + 8]);
        let xored = xor8(&block, &prev);
        let enc = des_encrypt_block(key, &xored);
        out[i..i + 8].copy_from_slice(&enc);
        prev = enc;
        i += 8;
    }
    Some(plain.len())
}

pub fn des_cbc_decrypt(key: &DesKey, iv: &DesBlock, cipher: &[u8], out: &mut [u8]) -> Option<usize> {
    if cipher.len() % 8 != 0 || out.len() < cipher.len() {
        return None;
    }
    let mut prev = *iv;
    let mut i = 0;
    while i < cipher.len() {
        let mut block = [0u8; 8];
        block.copy_from_slice(&cipher[i..i + 8]);
        let dec = des_decrypt_block(key, &block);
        let plain = xor8(&dec, &prev);
        out[i..i + 8].copy_from_slice(&plain);
        prev = block;
        i += 8;
    }
    Some(cipher.len())
}

pub fn des_mac(response_code: u8, payload: &[u8]) -> DesBlock {
    // FeliCa DES MAC as used by felica-rs: M0 = [Len, Code, 0,0,0,0,0,0]
    // Len = 2 + |payload| + 8 (MAC size) as used in secure frame.
    let len = (2 + payload.len() + 8) as u8;
    let mut mac = [0u8; 8];
    mac[0] = len;
    mac[1] = response_code;
    let mut i = 0;
    while i < payload.len() {
        let mut block = [0u8; 8];
        block.copy_from_slice(&payload[i..i + 8]);
        // felica-rs uses DES encrypt with block as key and mac as data
        mac = des_encrypt_block(&block, &mac);
        i += 8;
    }
    mac
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    let mut i = 0;
    while i < a.len() {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn des_known_vector() {
        let key = [0x13,0x34,0x57,0x79,0x9B,0xBC,0xDF,0xF1];
        let plain = [0x01,0x23,0x45,0x67,0x89,0xAB,0xCD,0xEF];
        let cipher = [0x85,0xE8,0x13,0x54,0x0F,0x0A,0xB4,0x05];
        assert_eq!(des_encrypt_block(&key, &plain), cipher);
        assert_eq!(des_decrypt_block(&key, &cipher), plain);
    }

    #[test]
    fn tdes2_known_vector() {
        // NIST SP 800-20 example style (two-key 3DES, EDE)
        let k1 = [0x01,0x23,0x45,0x67,0x89,0xAB,0xCD,0xEF];
        let k2 = [0x23,0x45,0x67,0x89,0xAB,0xCD,0xEF,0x01];
        let plain = [0x41,0x15,0x4D,0x4F,0x20,0x45,0x4D,0x59];
        let enc = tdes2_encrypt_block(&k1, &k2, &plain);
        assert_eq!(tdes2_decrypt_block(&k1, &k2, &enc), plain);
    }

    #[test]
    fn auth_context_round_trip() {
        let idm = [0x01,0x23,0x45,0x67,0x89,0xAB,0xCD,0xEF];
        let group_key = [0x11u8; 8];
        let user_key = [0x22u8; 8];
        let ctx = DesAuthContext::new(&idm, &group_key, &user_key);
        let r1 = [0x33u8; 8];
        let r2 = [0x44u8; 8];
        let c1a = ctx.encrypt_c1a(&r1);
        assert_eq!(ctx.decrypt_c1a(&c1a), r1);
        let c1b = ctx.encrypt_c1b(&r1);
        assert_eq!(ctx.decrypt_c1b(&c1b), r1);
        let c2a = ctx.encrypt_c2a(&r2);
        assert_eq!(ctx.decrypt_c2a(&c2a), r2);
        let c2b = ctx.encrypt_c2b(&r2);
        assert_eq!(ctx.decrypt_c2b(&c2b), r2);
    }
}
