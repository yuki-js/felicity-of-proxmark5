//! FeliCa target session: the active System, auth state, and command dispatch.
//!
//! The session owns the FeliCa specification state (active System, DES
//! authentication state) and turns a request frame into a response frame.

use super::authentication::{
    PendingAuth, SecureState, handle_authentication1, handle_authentication2,
};
use super::card::{
    get_system_status_response_for, read_without_encryption_response_for,
    request_response_response_for, request_service_response_for, request_service_v2_response_for,
    request_specification_version_response_for, request_system_code_response_for,
    reset_mode_response_for, search_service_code_response_for, write_without_encryption_response_for,
};
use super::read::read_response_for;
use super::write::write_response_for;
use crate::command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_GET_SYSTEM_STATUS, CMD_POLLING, CMD_READ,
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE, CMD_REQUEST_SERVICE_V2,
    CMD_REQUEST_SPECIFICATION_VERSION, CMD_REQUEST_SYSTEM_CODE, CMD_RESET_MODE,
    CMD_SEARCH_SERVICE_CODE, CMD_WRITE, CMD_WRITE_WITHOUT_ENCRYPTION,
};
use crate::frame::MAX_FRAME;
use crate::profile::CardProfile;

/// One response from a [`TargetSession`].
pub struct TargetReply {
    /// Response frame, including the target preamble and trailer.
    pub frame: [u8; MAX_FRAME],
    /// Number of valid bytes in [`frame`](Self::frame).
    pub len: usize,
    /// True when the request was a Polling command.
    pub polling: bool,
}

/// A FeliCa target session with one active System.
pub struct TargetSession {
    profile: CardProfile,
    active_system: Option<u16>,
    pending_auth: Option<PendingAuth>,
    secure: Option<SecureState>,
    rng: u64,
}

impl TargetSession {
    /// Creates a session over `profile`.
    pub fn new(profile: CardProfile) -> Self {
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        for &b in &profile.idm {
            rng ^= b as u64;
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
        Self {
            profile,
            active_system: None,
            pending_auth: None,
            secure: None,
            rng,
        }
    }

    /// Seeds the internal random generator used for Authentication1.
    pub fn seed(&mut self, seed: u64) {
        self.rng ^= seed;
        if self.rng == 0 {
            self.rng = 0x9e37_79b9_7f4a_7c15;
        }
    }

    /// Returns the profile this session answers from.
    pub fn profile(&self) -> &CardProfile {
        &self.profile
    }

    /// Handles one complete request frame and returns the response frame.
    ///
    /// A Polling request selects the active System and resets DES auth state.
    pub fn handle(&mut self, frame: &[u8]) -> Option<TargetReply> {
        let command = *frame.get(3)?;

        if command == CMD_POLLING {
            self.pending_auth = None;
            self.secure = None;
            if frame.len() != crate::POLL_FRAME_LEN as usize {
                return None;
            }

            let system_code = u16::from_be_bytes([*frame.get(4)?, *frame.get(5)?]);
            let selected = self.profile.system(system_code).or_else(|| {
                if system_code == 0xFFFF {
                    self.profile.systems.first()
                } else {
                    None
                }
            });
            self.active_system = selected.map(|system| system.code);

            let system = selected?;
            let request_code = *frame.get(6)?;
            let response_system = if request_code == 0x01 {
                system.code
            } else {
                system_code
            };
            let (poll, len) = crate::poll_response(
                &self.profile.idm,
                &self.profile.pmm,
                request_code,
                response_system,
            );
            let (tx, len) = crate::target_response_frame(&poll[..len])?;
            Some(TargetReply {
                frame: tx,
                len,
                polling: true,
            })
        } else {
            let random2 = if command == CMD_AUTHENTICATION1 {
                self.next_random()
            } else {
                [0u8; 8]
            };
            let system_code = self.active_system?;
            let system = self.profile.system(system_code)?;
            let ((frame_tx, len), polling) = match command {
                CMD_REQUEST_SERVICE => (
                    request_service_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_REQUEST_RESPONSE => (
                    request_response_response_for(frame, &self.profile)?,
                    false,
                ),
                CMD_READ_WITHOUT_ENCRYPTION => (
                    read_without_encryption_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_REQUEST_SYSTEM_CODE => (
                    request_system_code_response_for(frame, &self.profile)?,
                    false,
                ),
                CMD_SEARCH_SERVICE_CODE => (
                    search_service_code_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_WRITE_WITHOUT_ENCRYPTION => (
                    write_without_encryption_response_for(frame, &mut self.profile, system_code)?,
                    false,
                ),
                CMD_AUTHENTICATION1 => {
                    let reply = handle_authentication1(frame, &self.profile, system, random2)?;
                    self.pending_auth = Some(reply.pending);
                    self.secure = None;
                    ((reply.frame, reply.len), false)
                }
                CMD_AUTHENTICATION2 => {
                    let pending = self.pending_auth.as_ref()?;
                    let reply = handle_authentication2(frame, &self.profile, pending)?;
                    self.pending_auth = None;
                    self.secure = Some(reply.secure);
                    ((reply.frame, reply.len), false)
                }
                CMD_READ => {
                    let secure = self.secure.as_mut()?;
                    let reply = read_response_for(frame, &self.profile, system, secure)?;
                    (reply, false)
                }
                CMD_WRITE => {
                    let secure = self.secure.as_mut()?;
                    let reply = write_response_for(frame, &mut self.profile, system_code, secure)?;
                    (reply, false)
                }
                CMD_REQUEST_SERVICE_V2 => (
                    request_service_v2_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_REQUEST_SPECIFICATION_VERSION => (
                    request_specification_version_response_for(frame, &self.profile)?,
                    false,
                ),
                CMD_RESET_MODE => {
                    self.pending_auth = None;
                    self.secure = None;
                    (reset_mode_response_for(frame, &self.profile)?, false)
                }
                CMD_GET_SYSTEM_STATUS => (
                    get_system_status_response_for(frame, &self.profile)?,
                    false,
                ),
                _ => return None,
            };
            Some(TargetReply {
                frame: frame_tx,
                len,
                polling,
            })
        }
    }

    fn next_random(&mut self) -> [u8; 8] {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let val = x.wrapping_mul(0x2545F4914F6CDD1D);
        val.to_le_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{
        CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_READ, CMD_READ_WITHOUT_ENCRYPTION, CMD_WRITE,
        RES_AUTHENTICATION2, RES_READ, RES_WRITE,
    };
    use crate::profile::{AreaProfile, PROFILE_VERSION, ServiceProfile, SystemProfile};
    use crate::secure::des::{
        calculate_command_mac_des, check_packet_mac_des, decrypt_3des_block,
        decrypt_des_cbc_zero_iv_into, encrypt_3des_block, encrypt_des_block,
        encrypt_des_cbc_zero_iv_into, generate_service_keys_des,
    };
    use crate::test_support::target_request;
    use crate::TARGET_PREAMBLE;
    use heapless::Vec;
    use hex_literal::hex;

    fn keyed_profile() -> CardProfile {
        let mut system = SystemProfile {
            code: 0x1234,
            key: hex!("0011223344556677"),
            areas: Vec::new(),
            services: Vec::new(),
        };
        let _ = system.areas.push(AreaProfile {
            code: 0x0000,
            end_service_code: 0xFFFE,
            key: hex!("8899AABBCCDDEEFF"),
        });
        let mut service = ServiceProfile {
            code: 0x000B,
            attribute: 0x0B,
            key_version: 0x0001,
            key: hex!("FFEEDDCCBBAA9988"),
            blocks: Vec::new(),
        };
        let _ = service
            .blocks
            .push(hex!("000102030405060708090a0b0c0d0e0f"));
        let _ = service
            .blocks
            .push(hex!("101112131415161718191a1b1c1d1e1f"));
        let _ = system.services.push(service);
        let mut systems = Vec::new();
        let _ = systems.push(system);
        CardProfile {
            version: PROFILE_VERSION,
            idm: hex!("0102030405060708"),
            pmm: hex!("0001ffffffffffff"),
            slot_offset: 0,
            pwm: 0x0400,
            systems,
        }
    }

    #[test]
    fn auth_and_secure_read() {
        let profile = keyed_profile();
        let mut session = TargetSession::new(profile.clone());
        // poll
        let poll = crate::poll_frame(0x1234, 0);
        let reply = session.handle(&poll).expect("poll");
        assert!(reply.polling);

        let system = profile.system(0x1234).unwrap();
        let (group, user) = generate_service_keys_des(
            &system.key,
            &[system.areas[0].key],
            &[system.services[0].key],
        );
        let mut l = [0u8; 8];
        for i in 0..8 {
            l[i] = group[i] ^ profile.idm[i];
        }
        let alpha = encrypt_des_block(&user, &l);
        let beta = encrypt_des_block(&l, &alpha);
        let r1 = hex!("1112131415161718");
        let c1a = encrypt_3des_block(&r1, &alpha, &l);
        let mut data = profile.idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x0000u16.to_le_bytes());
        data.push(1);
        data.extend_from_slice(&0x000Bu16.to_le_bytes());
        data.extend_from_slice(&c1a);
        let req1 = target_request(CMD_AUTHENTICATION1, &data);
        let rep1 = session.handle(&req1).expect("auth1");
        let resp = &rep1.frame[TARGET_PREAMBLE + 12..TARGET_PREAMBLE + 28];
        let c1b: [u8; 8] = resp[0..8].try_into().unwrap();
        let c2a: [u8; 8] = resp[8..16].try_into().unwrap();
        let got_r1 = decrypt_3des_block(&c1b, &l, &beta);
        let r2 = decrypt_3des_block(&c2a, &l, &beta);
        assert_eq!(got_r1, r1);

        let c2b = encrypt_3des_block(&r2, &alpha, &l);
        let mut data2 = profile.idm.to_vec();
        data2.extend_from_slice(&c2b);
        let req2 = target_request(CMD_AUTHENTICATION2, &data2);
        let rep2 = session.handle(&req2).expect("auth2");
        assert_eq!(rep2.frame[TARGET_PREAMBLE + 3], RES_AUTHENTICATION2);

        // secure read block 0 of service 0
        let tn: u16 = 2;
        let tid = &r1[2..8];
        let mut plain = [0u8; 16]; // TN(2)+TID(6)+block_count(1)+block(2)=11 -> pad to 16
        plain[0..2].copy_from_slice(&tn.to_le_bytes());
        plain[2..8].copy_from_slice(tid);
        plain[8] = 1; // block count
        plain[9] = 0x80; // D0: 2-byte element, access mode 000, service order 0
        plain[10] = 0x00; // block number 0
        let mac = calculate_command_mac_des(CMD_READ, &plain).unwrap();
        let mut with_mac = [0u8; 24];
        with_mac[..16].copy_from_slice(&plain);
        with_mac[16..].copy_from_slice(&mac);
        let mut enc = [0u8; 24];
        encrypt_des_cbc_zero_iv_into(&with_mac, &r2, &mut enc).unwrap();
        let mut rd = profile.idm.to_vec();
        rd.extend_from_slice(&enc);
        let req3 = target_request(CMD_READ, &rd);
        let rep3 = session.handle(&req3).expect("read");
        assert_eq!(rep3.frame[TARGET_PREAMBLE + 3], RES_READ);
        let rlen = rep3.frame[TARGET_PREAMBLE + 2] as usize;
        let renc = &rep3.frame[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 2 + rlen];
        let mut rdec = [0u8; 64];
        decrypt_des_cbc_zero_iv_into(renc, &r2, &mut rdec[..renc.len()]).unwrap();
        assert!(check_packet_mac_des(&rdec[..renc.len()], RES_READ));
        assert_eq!(rdec[0..2], tn.to_le_bytes());
        assert_eq!(&rdec[2..8], tid);
        assert_eq!(rdec[8], 0x00); // SF1
        assert_eq!(rdec[9], 0x00); // SF2
        assert_eq!(rdec[10], 1); // block count
        assert_eq!(&rdec[11..27], &hex!("000102030405060708090a0b0c0d0e0f"));
    }

    #[test]
    fn read_without_encryption_rejected_for_keyed_service() {
        let mut profile = keyed_profile();
        // make service keyed
        profile.systems[0].services[0].attribute = 0x0A; // auth required, read-only
        let mut session = TargetSession::new(profile.clone());
        let poll = crate::poll_frame(0x1234, 0);
        session.handle(&poll).expect("poll");
        let mut data = profile.idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x000Bu16.to_le_bytes());
        data.push(1);
        data.extend_from_slice(&[0x80, 0x00]);
        let req = target_request(CMD_READ_WITHOUT_ENCRYPTION, &data);
        let rep = session.handle(&req).expect("resp");
        assert_eq!(
            rep.frame[TARGET_PREAMBLE + 3],
            crate::RES_READ_WITHOUT_ENCRYPTION
        );
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 0x01);
        assert_eq!(rep.frame[TARGET_PREAMBLE + 13], 0xA6);
    }

    #[test]
    fn auth_and_secure_write_then_read_back() {
        let profile = keyed_profile();
        let mut session = TargetSession::new(profile.clone());
        let poll = crate::poll_frame(0x1234, 0);
        session.handle(&poll).expect("poll");

        let system = &profile.systems[0];
        let (group, user) = generate_service_keys_des(
            &system.key,
            &[system.areas[0].key],
            &[system.services[0].key],
        );
        let mut l = [0u8; 8];
        for i in 0..8 { l[i] = group[i] ^ profile.idm[i]; }
        let alpha = encrypt_des_block(&user, &l);
        let beta = encrypt_des_block(&l, &alpha);
        let r1 = hex!("1112131415161718");
        let c1a = encrypt_3des_block(&r1, &alpha, &l);
        let mut data = profile.idm.to_vec();
        data.push(1); data.extend_from_slice(&0x0000u16.to_le_bytes());
        data.push(1); data.extend_from_slice(&0x000Bu16.to_le_bytes());
        data.extend_from_slice(&c1a);
        let rep1 = session.handle(&target_request(CMD_AUTHENTICATION1, &data)).expect("auth1");
        let resp = &rep1.frame[TARGET_PREAMBLE + 12..TARGET_PREAMBLE + 28];
        let c1b: [u8; 8] = resp[0..8].try_into().unwrap();
        let c2a: [u8; 8] = resp[8..16].try_into().unwrap();
        assert_eq!(decrypt_3des_block(&c1b, &l, &beta), r1);
        let r2 = decrypt_3des_block(&c2a, &l, &beta);
        let c2b = encrypt_3des_block(&r2, &alpha, &l);
        let mut data2 = profile.idm.to_vec(); data2.extend_from_slice(&c2b);
        let rep2 = session.handle(&target_request(CMD_AUTHENTICATION2, &data2)).expect("auth2");
        assert_eq!(rep2.frame[TARGET_PREAMBLE + 3], RES_AUTHENTICATION2);

        let tid = &r1[2..8];
        // secure write block 0
        let tn: u16 = 2;
        let mut plain = [0u8; 32]; // TN+TID+count+block_list(2)+data(16)=27 padded to 32
        plain[0..2].copy_from_slice(&tn.to_le_bytes());
        plain[2..8].copy_from_slice(tid);
        plain[8] = 1;
        plain[9] = 0x80;
        plain[10] = 0x00;
        plain[11..27].copy_from_slice(&hex!("a1a2a3a4a5a6a7a8a9aaabacadaeafb0"));
        let mac = calculate_command_mac_des(CMD_WRITE, &plain).unwrap();
        let mut with_mac = [0u8; 40];
        with_mac[..32].copy_from_slice(&plain);
        with_mac[32..].copy_from_slice(&mac);
        let mut enc = [0u8; 40];
        encrypt_des_cbc_zero_iv_into(&with_mac, &r2, &mut enc).unwrap();
        let mut wd = profile.idm.to_vec(); wd.extend_from_slice(&enc);
        let wrep = session.handle(&target_request(CMD_WRITE, &wd)).expect("write");
        assert_eq!(wrep.frame[TARGET_PREAMBLE + 3], RES_WRITE);
        let wlen = wrep.frame[TARGET_PREAMBLE + 2] as usize;
        let wenc = &wrep.frame[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 2 + wlen];
        let mut wdec = [0u8; 64];
        decrypt_des_cbc_zero_iv_into(wenc, &r2, &mut wdec[..wenc.len()]).unwrap();
        assert!(check_packet_mac_des(&wdec[..wenc.len()], RES_WRITE));
        assert_eq!(wdec[8], 0x00);
        assert_eq!(wdec[9], 0x00);

        // secure read back
        let tn2: u16 = 4;
        let mut rplain = [0u8; 16];
        rplain[0..2].copy_from_slice(&tn2.to_le_bytes());
        rplain[2..8].copy_from_slice(tid);
        rplain[8] = 1; rplain[9] = 0x80; rplain[10] = 0x00;
        let rmac = calculate_command_mac_des(CMD_READ, &rplain).unwrap();
        let mut rwm = [0u8; 24]; rwm[..16].copy_from_slice(&rplain); rwm[16..].copy_from_slice(&rmac);
        let mut renc_req = [0u8; 24]; encrypt_des_cbc_zero_iv_into(&rwm, &r2, &mut renc_req).unwrap();
        let mut rd = profile.idm.to_vec(); rd.extend_from_slice(&renc_req);
        let rrep = session.handle(&target_request(CMD_READ, &rd)).expect("read");
        let rlen = rrep.frame[TARGET_PREAMBLE + 2] as usize;
        let renc = &rrep.frame[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 2 + rlen];
        let mut rdec = [0u8; 64];
        decrypt_des_cbc_zero_iv_into(renc, &r2, &mut rdec[..renc.len()]).unwrap();
        assert_eq!(&rdec[11..27], &hex!("a1a2a3a4a5a6a7a8a9aaabacadaeafb0"));
    }
}
