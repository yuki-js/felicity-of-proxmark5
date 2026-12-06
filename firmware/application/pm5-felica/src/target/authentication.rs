//! DES Authentication1/2 target handling.

use crate::command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, RES_AUTHENTICATION1, RES_AUTHENTICATION2,
};
use crate::frame::{MAX_FRAME, request_payload, target_frame, target_frame_no_idm};
use crate::profile::{CardProfile, SystemProfile};
use crate::secure::des::{
    AuthenticationContext, calculate_command_mac_des, encrypt_des_cbc_zero_iv_into,
    generate_service_keys_des,
};

/// Pending Authentication1 state, waiting for Authentication2.
#[derive(Clone)]
pub struct PendingAuth {
    /// Authentication challenge context derived from the selected nodes.
    pub context: AuthenticationContext,
    /// Random R1 decrypted from Challenge1A.
    pub random1: [u8; 8],
    /// Random R2 generated for Challenge2A.
    pub random2: [u8; 8],
    /// Service codes authenticated by this session, in Auth1 order.
    pub service_codes: [u16; 16],
    /// Number of authenticated service codes.
    pub service_count: usize,
}

/// Established DES secure session state.
#[derive(Clone)]
pub struct SecureState {
    /// Session key R2.
    pub session_key: [u8; 8],
    /// Transaction number.
    pub transaction_number: u16,
    /// Transaction ID (last 6 bytes of R1).
    pub transaction_id: [u8; 6],
    /// Service codes authenticated by this session, in Auth1 order.
    pub service_codes: [u16; 16],
    /// Number of authenticated service codes.
    pub service_count: usize,
}

/// Result of a successful Authentication1.
pub struct Auth1Reply {
    /// Response frame.
    pub frame: [u8; MAX_FRAME],
    /// Response length.
    pub len: usize,
    /// Pending auth state for Authentication2.
    pub pending: PendingAuth,
}

/// Result of a successful Authentication2.
pub struct Auth2Reply {
    /// Response frame.
    pub frame: [u8; MAX_FRAME],
    /// Response length.
    pub len: usize,
    /// Established secure session state.
    pub secure: SecureState,
}

/// Handles Authentication1 (0x10).
pub fn handle_authentication1(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
    random2: [u8; 8],
) -> Option<Auth1Reply> {
    let payload = request_payload(request, CMD_AUTHENTICATION1)?;
    // 0x10, IDm(8), area_count(1), area_codes(2a), service_count(1), service_codes(2s), challenge1A(8)
    if payload.len() < 11 || payload[1..9] != profile.idm {
        return None;
    }
    let area_count = payload[9] as usize;
    let areas_end = 10 + area_count.checked_mul(2)?;
    let service_count = *payload.get(areas_end)? as usize;
    let services_end = areas_end
        .checked_add(1)?
        .checked_add(service_count.checked_mul(2)?)?;
    let challenge_end = services_end.checked_add(8)?;
    if payload.len() != challenge_end {
        return None;
    }

    let mut area_keys: [[u8; 8]; 8] = [[0u8; 8]; 8];
    if area_count > area_keys.len() {
        return None;
    }
    for i in 0..area_count {
        let off = 10 + i * 2;
        let code = u16::from_le_bytes([payload[off], payload[off + 1]]);
        let area = system.area(code)?;
        area_keys[i] = area.key;
    }

    let mut service_keys: [[u8; 8]; 16] = [[0u8; 8]; 16];
    let mut service_codes = [0u16; 16];
    if service_count > service_keys.len() {
        return None;
    }
    for i in 0..service_count {
        let off = areas_end + 1 + i * 2;
        let code = u16::from_le_bytes([payload[off], payload[off + 1]]);
        let service = system.service(code)?;
        service_codes[i] = code;
        service_keys[i] = service.key;
    }

    let (group_key, user_key) = generate_service_keys_des(
        system.system_node_key()?,
        &area_keys[..area_count],
        &service_keys[..service_count],
    );
    let context = AuthenticationContext::new(&profile.idm, &group_key, &user_key);

    let mut challenge1a = [0u8; 8];
    challenge1a.copy_from_slice(&payload[services_end..challenge_end]);
    let random1 = context.decrypt_challenge1a(&challenge1a);
    let challenge1b = context.encrypt_challenge1b(&random1);
    let challenge2a = context.encrypt_challenge2a(&random2);

    let mut data = [0u8; 16];
    data[..8].copy_from_slice(&challenge1b);
    data[8..].copy_from_slice(&challenge2a);
    let (frame, len) = target_frame(&profile.idm, RES_AUTHENTICATION1, &data)?;

    Some(Auth1Reply {
        frame,
        len,
        pending: PendingAuth {
            context,
            random1,
            random2,
            service_codes,
            service_count,
        },
    })
}

/// Handles Authentication2 (0x12).
pub fn handle_authentication2(
    request: &[u8],
    profile: &CardProfile,
    pending: &PendingAuth,
) -> Option<Auth2Reply> {
    let payload = request_payload(request, CMD_AUTHENTICATION2)?;
    // 0x12, IDm(8), challenge2B(8)
    if payload.len() != 17 || payload[1..9] != profile.idm {
        return None;
    }

    let mut challenge2b = [0u8; 8];
    challenge2b.copy_from_slice(&payload[9..17]);
    let random2 = pending.context.decrypt_challenge2b(&challenge2b);
    if !ct_eq(&random2, &pending.random2) {
        return None;
    }

    let transaction_number: u16 = 1;
    let mut transaction_id = [0u8; 6];
    transaction_id.copy_from_slice(&pending.random1[2..8]);

    let mut plain = [0u8; 24];
    plain[0..2].copy_from_slice(&transaction_number.to_le_bytes());
    plain[2..8].copy_from_slice(&transaction_id);
    plain[8..16].copy_from_slice(&profile.idm); // IDi = IDm for this target
    plain[16..24].copy_from_slice(&profile.pmm); // PMi = PMm for this target

    let mac = calculate_command_mac_des(RES_AUTHENTICATION2, &plain).ok()?;
    let mut plain_with_mac = [0u8; 32];
    plain_with_mac[..24].copy_from_slice(&plain);
    plain_with_mac[24..].copy_from_slice(&mac);

    let mut encrypted = [0u8; 32];
    encrypt_des_cbc_zero_iv_into(&plain_with_mac, &pending.random2, &mut encrypted).ok()?;
    let (frame, len) = target_frame_no_idm(RES_AUTHENTICATION2, &encrypted)?;

    Some(Auth2Reply {
        frame,
        len,
        secure: SecureState {
            session_key: pending.random2,
            transaction_number,
            transaction_id,
            service_codes: pending.service_codes,
            service_count: pending.service_count,
        },
    })
}

fn ct_eq(a: &[u8; 8], b: &[u8; 8]) -> bool {
    let mut diff = 0u8;
    for i in 0..8 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{AreaNode, Node, PROFILE_VERSION, ServiceNode, SystemNode, SystemProfile};
    use crate::secure::des::{
        check_packet_mac_des, decrypt_3des_block, decrypt_des_cbc_zero_iv_into, encrypt_3des_block,
        encrypt_des_block,
    };
    use crate::test_support::target_request;
    use crate::TARGET_PREAMBLE;
    use heapless::Vec;
    use hex_literal::hex;

    fn keyed_profile() -> CardProfile {
        let mut system = SystemProfile {
            system_code: 0x1234,
            nodes: Vec::new(),
        };
        let _ = system.nodes.push(Node::System(SystemNode {
            key_version: 0x0001,
            key: hex!("0011223344556677"),
        }));
        let _ = system.nodes.push(Node::Area(AreaNode {
            area_code: 0x0000,
            end_service_code: 0xFFFE,
            key_version: 0x0001,
            key: hex!("8899AABBCCDDEEFF"),
        }));
        let mut blocks = Vec::new();
        let _ = blocks.push(hex!("000102030405060708090a0b0c0d0e0f"));
        let _ = blocks.push(hex!("101112131415161718191a1b1c1d1e1f"));
        let _ = system.nodes.push(Node::Service(ServiceNode {
            service_code: 0x000B,
            attribute: 0x0B,
            key_version: 0x0001,
            key: hex!("FFEEDDCCBBAA9988"),
            blocks,
        }));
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
    fn auth1_auth2_round_trip() {
        let profile = keyed_profile();
        let system = profile.system(0x1234).unwrap();
        let (group, user) = generate_service_keys_des(
            system.system_node_key().unwrap(),
            &[system.area(0x0000).unwrap().key],
            &[system.service(0x000B).unwrap().key],
        );
        let mut l = [0u8; 8];
        for i in 0..8 {
            l[i] = group[i] ^ profile.idm[i];
        }
        let alpha = encrypt_des_block(&user, &l);
        let beta = encrypt_des_block(&l, &alpha);
        let r1 = hex!("1112131415161718");
        let r2 = hex!("2122232425262728");

        let c1a = encrypt_3des_block(&r1, &alpha, &l);
        let mut data = profile.idm.to_vec();
        data.push(1);
        data.extend_from_slice(&0x0000u16.to_le_bytes());
        data.push(1);
        data.extend_from_slice(&0x000Bu16.to_le_bytes());
        data.extend_from_slice(&c1a);
        let request = target_request(CMD_AUTHENTICATION1, &data);

        let reply = handle_authentication1(&request, &profile, system, r2).expect("auth1");
        assert_eq!(reply.frame[TARGET_PREAMBLE + 3], RES_AUTHENTICATION1);
        let resp_data = &reply.frame[TARGET_PREAMBLE + 12..TARGET_PREAMBLE + 12 + 16];
        let c1b: [u8; 8] = resp_data[0..8].try_into().unwrap();
        let c2a: [u8; 8] = resp_data[8..16].try_into().unwrap();
        assert_eq!(decrypt_3des_block(&c1b, &l, &beta), r1);
        assert_eq!(decrypt_3des_block(&c2a, &l, &beta), r2);

        let c2b = encrypt_3des_block(&r2, &alpha, &l);
        let mut data2 = profile.idm.to_vec();
        data2.extend_from_slice(&c2b);
        let req2 = target_request(CMD_AUTHENTICATION2, &data2);
        let reply2 = handle_authentication2(&req2, &profile, &reply.pending).expect("auth2");
        assert_eq!(reply2.frame[TARGET_PREAMBLE + 3], RES_AUTHENTICATION2);
        let len = reply2.frame[TARGET_PREAMBLE + 2] as usize;
        let enc = &reply2.frame[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 2 + len];
        let mut dec = [0u8; 32];
        decrypt_des_cbc_zero_iv_into(enc, &r2, &mut dec).unwrap();
        assert_eq!(u16::from_le_bytes([dec[0], dec[1]]), 1);
        assert_eq!(&dec[2..8], &r1[2..8]);
        assert_eq!(&dec[8..16], &profile.idm);
        assert_eq!(&dec[16..24], &profile.pmm);
        assert!(check_packet_mac_des(&dec, RES_AUTHENTICATION2));
        assert_eq!(reply2.secure.session_key, r2);
    }
}
