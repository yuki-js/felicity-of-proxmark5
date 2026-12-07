//! FeliCa target session: the active System, auth state, and command dispatch.
//!
//! The session owns the FeliCa specification state (active System, DES
//! authentication state) and turns a request frame into a response frame.

use super::authentication::{
    PendingAuth, SecureState, handle_authentication1, handle_authentication2,
};
use super::card::{
    get_system_status_response_for, read_without_encryption_response_for,
    request_product_information_response_for, request_response_response_for,
    request_service_response_for, request_specification_version_response_for,
    request_system_code_response_for, reset_mode_response_for, search_service_code_response_for,
    write_without_encryption_response_for,
};
use super::read::read_response_for;
use crate::command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_GET_SYSTEM_STATUS, CMD_POLLING, CMD_READ,
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_PRODUCT_INFORMATION, CMD_REQUEST_RESPONSE,
    CMD_REQUEST_SERVICE, CMD_REQUEST_SPECIFICATION_VERSION, CMD_REQUEST_SYSTEM_CODE,
    CMD_RESET_MODE, CMD_SEARCH_SERVICE_CODE, CMD_WRITE_WITHOUT_ENCRYPTION,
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

/// FeliCa mode of the active System session (Table 4-1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetMode {
    Mode0,
    Mode1,
    Mode2,
}

impl TargetMode {
    fn code(self) -> u8 {
        match self {
            Self::Mode0 => 0,
            Self::Mode1 => 1,
            Self::Mode2 => 2,
        }
    }
}

/// A FeliCa target session with one active System.
pub struct TargetSession {
    profile: CardProfile,
    active_system: Option<u16>,
    pending_auth: Option<PendingAuth>,
    secure: Option<SecureState>,
    prev_tn_tid: Option<(u16, [u8; 6])>,
    mode: TargetMode,
    rng: u64,
}

impl TargetSession {
    /// Creates a session over `profile`.
    pub fn new(profile: CardProfile) -> Self {
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        for system in profile.systems.iter() {
            for &b in &system.idm {
                rng ^= b as u64;
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            }
        }
        Self {
            profile,
            active_system: None,
            pending_auth: None,
            secure: None,
            prev_tn_tid: None,
            mode: TargetMode::Mode0,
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
            if frame.len() != crate::POLL_FRAME_LEN as usize {
                return None;
            }

            let system_code = u16::from_be_bytes([*frame.get(4)?, *frame.get(5)?]);
            // Each 0xFF byte in the requested System Code is a wildcard. The
            // first matching System in profile order is selected, so a FFFFh
            // request selects the first System.
            let selected = self
                .profile
                .systems
                .iter()
                .find(|system| crate::polling_system_matches(system_code, system.code));
            let system = selected?;
            // Selecting a System lands in Mode 0 with auth state cleared.
            // Polling itself does not enter Mode 1; Authentication1 does.
            // Polling is always accepted here, even for the already-selected
            // System in Mode 1/2: this powered session persists across RF
            // field gaps (the platform has no field-off notification), so
            // rejecting it would wedge the emulator after an interrupted
            // authentication, where a passive card would have reset on
            // power loss and accepted the next Polling.
            self.pending_auth = None;
            self.secure = None;
            self.prev_tn_tid = None;
            self.mode = TargetMode::Mode0;
            self.active_system = Some(system.code);
            let request_code = *frame.get(6)?;
            let response_system = if request_code == 0x01 {
                system.code
            } else {
                system_code
            };
            let (poll, len) = crate::poll_response(
                &system.idm,
                &system.pmm,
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
            // Secure Read carries no IDm and uses the established session
            // system. Every other command is routed by the IDm it carries:
            // addressing another registered system switches to it in Mode 0,
            // and an unregistered IDm draws no response.
            let system_code = if command == CMD_READ {
                self.active_system?
            } else {
                let idm: [u8; 8] = frame.get(4..12)?.try_into().ok()?;
                let routed = self
                    .profile
                    .systems
                    .iter()
                    .find(|system| system.idm == idm)?
                    .code;
                if self.active_system != Some(routed) {
                    self.pending_auth = None;
                    self.secure = None;
                    self.prev_tn_tid = None;
                    self.mode = TargetMode::Mode0;
                    self.active_system = Some(routed);
                }
                routed
            };
            let system = self.profile.system(system_code)?;
            let ((frame_tx, len), polling) = match command {
                CMD_REQUEST_SERVICE => (request_service_response_for(frame, system)?, false),
                CMD_REQUEST_RESPONSE => (
                    request_response_response_for(frame, system, self.mode.code())?,
                    false,
                ),
                CMD_READ_WITHOUT_ENCRYPTION => {
                    (read_without_encryption_response_for(frame, system)?, false)
                }
                CMD_REQUEST_SYSTEM_CODE => (
                    request_system_code_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_SEARCH_SERVICE_CODE => {
                    (search_service_code_response_for(frame, system)?, false)
                }
                CMD_GET_SYSTEM_STATUS => (get_system_status_response_for(frame, system)?, false),
                CMD_REQUEST_PRODUCT_INFORMATION => (
                    request_product_information_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_REQUEST_SPECIFICATION_VERSION => (
                    request_specification_version_response_for(frame, &self.profile, system)?,
                    false,
                ),
                CMD_RESET_MODE => {
                    let reply = reset_mode_response_for(frame, system)?;
                    self.pending_auth = None;
                    self.secure = None;
                    self.prev_tn_tid = None;
                    self.mode = TargetMode::Mode0;
                    (reply, false)
                }
                CMD_WRITE_WITHOUT_ENCRYPTION => (
                    write_without_encryption_response_for(frame, &mut self.profile, system_code)?,
                    false,
                ),
                CMD_AUTHENTICATION1 => {
                    let reply = handle_authentication1(frame, system, random2)?;
                    if let Some(secure) = &self.secure {
                        self.prev_tn_tid =
                            Some((secure.transaction_number, secure.transaction_id));
                    }
                    self.pending_auth = Some(reply.pending);
                    self.secure = None;
                    self.mode = TargetMode::Mode1;
                    ((reply.frame, reply.len), false)
                }
                CMD_AUTHENTICATION2 => {
                    let pending = self.pending_auth.as_ref()?;
                    let mut tid = [0u8; 6];
                    tid.copy_from_slice(&pending.random1[2..8]);
                    let tn0 = match self.prev_tn_tid {
                        Some((tn, prev_tid)) if prev_tid == tid => tn,
                        _ => 0,
                    };
                    let reply = handle_authentication2(frame, system, pending, tn0)?;
                    self.pending_auth = None;
                    self.prev_tn_tid = Some((
                        reply.secure.transaction_number,
                        reply.secure.transaction_id,
                    ));
                    self.secure = Some(reply.secure);
                    self.mode = TargetMode::Mode2;
                    ((reply.frame, reply.len), false)
                }
                CMD_READ => {
                    let secure = self.secure.as_mut()?;
                    let reply = read_response_for(frame, system, secure)?;
                    self.prev_tn_tid =
                        Some((secure.transaction_number, secure.transaction_id));
                    (reply, false)
                }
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
        CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_READ, CMD_READ_WITHOUT_ENCRYPTION,
        CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE, CMD_REQUEST_SYSTEM_CODE, CMD_RESET_MODE,
        RES_AUTHENTICATION2, RES_READ, RES_REQUEST_RESPONSE, RES_REQUEST_SERVICE,
        RES_REQUEST_SYSTEM_CODE, RES_RESET_MODE,
    };
    use crate::profile::{CardProfile, NodeEntry, PROFILE_VERSION, SYSTEM_NODE_CODE, SystemProfile};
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
            idm: hex!("0102030405060708"),
            pmm: hex!("0001ffffffffffff"),
            nodes: Vec::new(),
            blocks: Vec::new(),
            system_status: None,
        };
        let _ = system.nodes.push(
            NodeEntry::from_code(0x0000, hex!("8899AABBCCDDEEFF"), 0x0001, 0xFFFE, 0, 0).unwrap(),
        );
        let _ = system
            .blocks
            .push(hex!("000102030405060708090a0b0c0d0e0f"));
        let _ = system
            .blocks
            .push(hex!("101112131415161718191a1b1c1d1e1f"));
        let _ = system.nodes.push(
            NodeEntry::from_code(0x000B, hex!("FFEEDDCCBBAA9988"), 0x0001, 0, 0, 2).unwrap(),
        );
        let _ = system.nodes.push(
            NodeEntry::from_code(SYSTEM_NODE_CODE, hex!("0011223344556677"), 0x0001, 0, 0, 0)
                .unwrap(),
        );
        system.nodes.sort_unstable_by_key(|node| node.code);
        let mut systems = Vec::new();
        let _ = systems.push(system);
        CardProfile {
            version: PROFILE_VERSION,
            slot_offset: 0,
            pwm: 0x0400,
            systems,
            product_information: None,
            specification_version: None,
        }
    }

    #[test]
    fn polling_wildcard_system_codes_select_system() {
        let profile = keyed_profile();
        for request in [0x1234u16, 0x12FF, 0xFF34, 0xFFFF] {
            let mut session = TargetSession::new(profile.clone());
            let reply = session
                .handle(&crate::poll_frame(request, 0))
                .expect("poll selects the matching system");
            assert!(reply.polling);
        }
        for request in [0x1235u16, 0x9999, 0x0000] {
            let mut session = TargetSession::new(profile.clone());
            assert!(
                session.handle(&crate::poll_frame(request, 0)).is_none(),
                "request {request:#06X} must not select a system"
            );
        }
    }

    #[test]
    fn polling_wildcard_selects_matching_system_and_reports_its_code() {
        let mut profile = keyed_profile();
        let mut second = profile.systems[0].clone();
        second.code = 0x5678;
        second.idm = hex!("1112131415161718");
        profile.systems.push(second).unwrap();

        let mut session = TargetSession::new(profile);
        let mut poll = crate::poll_frame(0xFF78, 0);
        poll[6] = 0x01; // Request Code: return the selected System Code.
        let crc = crate::crc16_xmodem(&poll[2..8]);
        poll[8..10].copy_from_slice(&crc.to_be_bytes());
        let reply = session.handle(&poll).expect("poll");
        assert_eq!(&reply.frame[10..18], &hex!("1112131415161718"));
        assert_eq!(&reply.frame[26..28], &0x5678u16.to_be_bytes());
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
        let mode_req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let mode_rep = session.handle(&mode_req).expect("request response mode0");
        assert_eq!(
            mode_rep.frame[TARGET_PREAMBLE + 3],
            RES_REQUEST_RESPONSE
        );
        assert_eq!(mode_rep.frame[TARGET_PREAMBLE + 12], 0x00);
        let system_key = system.system_node().unwrap().key;
        let area_key = system.area(0x0000).unwrap().key;
        let service_key = system.service(0x000B).unwrap().key;
        let (group, user) = generate_service_keys_des(&system_key, &[area_key], &[service_key]);
        let mut l = [0u8; 8];
        for i in 0..8 {
            l[i] = group[i] ^ system.idm[i];
        }
        let alpha = encrypt_des_block(&user, &l);
        let beta = encrypt_des_block(&l, &alpha);
        let r1 = hex!("1112131415161718");
        let c1a = encrypt_3des_block(&r1, &alpha, &l);
        let mut data = system.idm.to_vec();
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

        let mode_req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let mode_rep = session.handle(&mode_req).expect("request response mode1");
        assert_eq!(mode_rep.frame[TARGET_PREAMBLE + 12], 0x01);

        let c2b = encrypt_3des_block(&r2, &alpha, &l);
        let mut data2 = system.idm.to_vec();
        data2.extend_from_slice(&c2b);
        let req2 = target_request(CMD_AUTHENTICATION2, &data2);
        let rep2 = session.handle(&req2).expect("auth2");
        assert_eq!(rep2.frame[TARGET_PREAMBLE + 3], RES_AUTHENTICATION2);

        let mode_req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let mode_rep = session.handle(&mode_req).expect("request response mode2");
        assert_eq!(mode_rep.frame[TARGET_PREAMBLE + 12], 0x02);

        // secure read block 0 of service 0
        let tn: u16 = 1;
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
        let rd = enc.to_vec();
        let req3 = target_request(CMD_READ, &rd);
        let rep3 = session.handle(&req3).expect("read");
        assert_eq!(rep3.frame[TARGET_PREAMBLE + 3], RES_READ);
        let rlen = rep3.frame[TARGET_PREAMBLE + 2] as usize;
        let renc = &rep3.frame[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 2 + rlen];
        let mut rdec = [0u8; 64];
        decrypt_des_cbc_zero_iv_into(renc, &r2, &mut rdec[..renc.len()]).unwrap();
        assert!(check_packet_mac_des(&rdec[..renc.len()], RES_READ));
        assert_eq!(rdec[0..2], (tn + 1).to_le_bytes());
        assert_eq!(&rdec[2..8], tid);
        assert_eq!(rdec[8], 0x00); // SF1
        assert_eq!(rdec[9], 0x00); // SF2
        assert_eq!(rdec[10], 1); // block count
        assert_eq!(&rdec[11..27], &hex!("000102030405060708090a0b0c0d0e0f"));

        // Polling the selected System again starts a new session: it is
        // accepted, clears the secure state, and lands in Mode 0. (A
        // passive card would reject this within one field-on session, but
        // it resets on power loss between sessions, and this powered
        // session cannot detect field gaps.)
        let poll_again = crate::poll_frame(0x1234, 0);
        let poll_rep = session.handle(&poll_again).expect("poll again");
        assert!(poll_rep.polling);
        let mode_req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let mode_rep = session
            .handle(&mode_req)
            .expect("request response mode0 after repoll");
        assert_eq!(mode_rep.frame[TARGET_PREAMBLE + 12], 0x00);

        // The previous secure session is gone, so a secure Read now draws
        // no response even with the next transaction number.
        let tn2: u16 = 3;
        let mut plain2 = [0u8; 16];
        plain2[0..2].copy_from_slice(&tn2.to_le_bytes());
        plain2[2..8].copy_from_slice(tid);
        plain2[8] = 1; // block count
        plain2[9] = 0x80; // 2-byte element, access mode 0, service order 0
        plain2[10] = 0x01; // block number 1
        let mac2 = calculate_command_mac_des(CMD_READ, &plain2).unwrap();
        let mut with_mac2 = [0u8; 24];
        with_mac2[..16].copy_from_slice(&plain2);
        with_mac2[16..].copy_from_slice(&mac2);
        let mut enc2 = [0u8; 24];
        encrypt_des_cbc_zero_iv_into(&with_mac2, &r2, &mut enc2).unwrap();
        let req4 = target_request(CMD_READ, &enc2);
        assert!(session.handle(&req4).is_none());
    }

    #[test]
    fn read_without_encryption_rejected_for_keyed_service() {
        let mut profile = keyed_profile();
        // make service keyed: attribute 0x0A is auth required, read-only
        profile.systems[0].nodes[1].code = 0x000A;
        let idm = profile.systems[0].idm;
        let mut session = TargetSession::new(profile.clone());
        let poll = crate::poll_frame(0x1234, 0);
        session.handle(&poll).expect("poll");
        let mut data = idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x000Au16.to_le_bytes());
        data.push(1);
        data.extend_from_slice(&[0x80, 0x00]);
        let req = target_request(CMD_READ_WITHOUT_ENCRYPTION, &data);
        let rep = session.handle(&req).expect("resp");
        assert_eq!(
            rep.frame[TARGET_PREAMBLE + 3],
            crate::RES_READ_WITHOUT_ENCRYPTION
        );
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 0x01);
        assert_eq!(rep.frame[TARGET_PREAMBLE + 13], 0xA5);
    }

    #[test]
    fn idm_routed_commands_answer_without_poll() {
        let profile = keyed_profile();
        let system = profile.system(0x1234).unwrap().clone();
        let mut session = TargetSession::new(profile);

        // Request Service for an unregistered node in the addressed system
        // answers with key version FFFFh even before any Polling.
        let mut data = system.idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x0009u16.to_le_bytes());
        let req = target_request(CMD_REQUEST_SERVICE, &data);
        let rep = session.handle(&req).expect("request service");
        assert_eq!(rep.frame[TARGET_PREAMBLE + 3], RES_REQUEST_SERVICE);
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 1);
        assert_eq!(
            &rep.frame[TARGET_PREAMBLE + 13..TARGET_PREAMBLE + 15],
            &[0xFF, 0xFF]
        );

        // Request System Code answers with the addressed system's IDm.
        let req = target_request(CMD_REQUEST_SYSTEM_CODE, &system.idm);
        let rep = session.handle(&req).expect("request system code");
        assert_eq!(rep.frame[TARGET_PREAMBLE + 3], RES_REQUEST_SYSTEM_CODE);
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 1);
        assert_eq!(
            &rep.frame[TARGET_PREAMBLE + 13..TARGET_PREAMBLE + 15],
            &[0x12, 0x34]
        );

        // Request Response reports Mode 0 before any Polling.
        let req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let rep = session.handle(&req).expect("request response");
        assert_eq!(rep.frame[TARGET_PREAMBLE + 3], RES_REQUEST_RESPONSE);
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 0x00);

        // An unregistered IDm draws no response.
        let mut foreign = system.idm;
        foreign[7] ^= 0xFF;
        let req = target_request(CMD_REQUEST_SYSTEM_CODE, &foreign);
        assert!(session.handle(&req).is_none());
    }

    #[test]
    fn reset_mode_returns_session_to_mode0() {
        let profile = keyed_profile();
        let system = profile.system(0x1234).unwrap().clone();
        let mut session = TargetSession::new(profile);

        let poll = crate::poll_frame(0x1234, 0);
        session.handle(&poll).expect("poll");

        let mut reset_data = system.idm.to_vec();
        reset_data.extend_from_slice(&[0x00, 0x00]);
        let req = target_request(CMD_RESET_MODE, &reset_data);
        let rep = session.handle(&req).expect("reset mode");
        assert_eq!(rep.frame[TARGET_PREAMBLE + 3], RES_RESET_MODE);
        assert_eq!(&rep.frame[TARGET_PREAMBLE + 12..TARGET_PREAMBLE + 14], &[0x00, 0x00]);

        let req = target_request(CMD_REQUEST_RESPONSE, &system.idm);
        let rep = session.handle(&req).expect("request response");
        assert_eq!(rep.frame[TARGET_PREAMBLE + 12], 0x00);
    }
}
