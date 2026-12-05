use crate::command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_READ, CMD_WRITE,
    RES_AUTHENTICATION1, RES_AUTHENTICATION2, RES_READ, RES_WRITE,
};
use crate::des_crypto::{
    DesAuthContext, constant_time_eq, des_cbc_decrypt, des_cbc_encrypt, des_mac,
    derive_group_key, derive_user_key,
};
use crate::frame::{MAX_FRAME, request_payload};
use crate::profile::{BLOCK_SIZE, CardProfile, SystemProfile};
use super::session::{PendingAuth, SecureSession};

const MAX_BLOCKS: usize = 4;

fn write_frame_no_idm(response_code: u8, data: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    // response frame: sync(2) + len(1) + response_code(1) + data + crc(2), then preamble/trailer handled by target_frame?
    // target_frame() always inserts IDm. We need a raw frame.
    let mut tx = [0u8; MAX_FRAME];
    let preamble = 6usize;
    let len = 1 + data.len() + 2; // cmd + data + crc
    let start = preamble;
    tx[start] = 0xB2;
    tx[start + 1] = 0x4D;
    tx[start + 2] = len as u8;
    tx[start + 3] = response_code;
    tx[start + 4..start + 4 + data.len()].copy_from_slice(data);
    let crc = crate::crc::crc16_xmodem(&tx[start + 2..start + 4 + data.len()]);
    let crc_pos = start + 4 + data.len();
    tx[crc_pos..crc_pos + 2].copy_from_slice(&crc.to_be_bytes());
    let total = preamble + 2 + 1 + 1 + data.len() + 2 + 2; // preamble + sync+len+cmd+data+crc+trailer
    Some((tx, total))
}

fn parse_areas_services(payload: &[u8]) -> Option<(heapless::Vec<u16, 16>, heapless::Vec<u16, 16>, usize)> {
    // payload: cmd(1)+idm(8)+area_count(1)+areas(2a)+service_count(1)+services(2s)+challenge(8)
    if payload.len() < 10 { return None; }
    let area_count = payload[9] as usize;
    let mut off = 10;
    let mut areas: heapless::Vec<u16, 16> = heapless::Vec::new();
    for _ in 0..area_count {
        if off + 2 > payload.len() { return None; }
        let _ = areas.push(u16::from_le_bytes([payload[off], payload[off + 1]]));
        off += 2;
    }
    if off >= payload.len() { return None; }
    let service_count = payload[off] as usize;
    off += 1;
    let mut services: heapless::Vec<u16, 16> = heapless::Vec::new();
    for _ in 0..service_count {
        if off + 2 > payload.len() { return None; }
        let _ = services.push(u16::from_le_bytes([payload[off], payload[off + 1]]));
        off += 2;
    }
    Some((areas, services, off))
}

pub fn authentication1_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
    random2: [u8; 8],
) -> Option<([u8; MAX_FRAME], usize, PendingAuth)> {
    let payload = request_payload(request, CMD_AUTHENTICATION1)?;
    if payload.len() < 1 + 8 + 1 + 1 + 8 { return None; }
    if payload[1..9] != profile.idm { return None; }
    let (areas, services, off) = parse_areas_services(payload)?;
    if payload.len() != off + 8 { return None; }
    let mut challenge1a = [0u8; 8];
    challenge1a.copy_from_slice(&payload[off..off + 8]);

    // derive keys
    let mut area_keys: heapless::Vec<[u8; 8], 8> = heapless::Vec::new();
    for &ac in areas.iter() {
        let mut found = None;
        for a in system.areas.iter() { if a.code == ac { found = Some(a.key); break; } }
        let key = found.unwrap_or(system.system_key);
        let _ = area_keys.push(key);
    }
    let group_key = derive_group_key(&system.system_key, &area_keys);
    let mut service_keys: heapless::Vec<[u8; 8], 16> = heapless::Vec::new();
    for &sc in services.iter() {
        let mut found = None;
        for s in system.services.iter() { if s.code == sc { found = Some(s.key); break; } }
        let key = found.unwrap_or([0u8; 8]);
        let _ = service_keys.push(key);
    }
    let user_key = derive_user_key(&group_key, &service_keys);
    let ctx = DesAuthContext::new(&profile.idm, &group_key, &user_key);

    // decrypt reader challenge
    let random1 = ctx.decrypt_c1a(&challenge1a);
    let challenge1b = ctx.encrypt_c1b(&random1);
    let challenge2a = ctx.encrypt_c2a(&random2);

    let mut data = [0u8; 16];
    data[0..8].copy_from_slice(&challenge1b);
    data[8..16].copy_from_slice(&challenge2a);
    let (tx, len) = crate::frame::target_frame(&profile.idm, RES_AUTHENTICATION1, &data)?;

    let mut svc_codes = [0u16; 16];
    let mut n = 0usize;
    for &sc in services.iter() { if n < 16 { svc_codes[n] = sc; n += 1; } }
    let pending = PendingAuth {
        system_code: system.code,
        random1,
        random2,
        alpha: ctx.alpha,
        beta: ctx.beta,
        l: ctx.l,
        service_codes: svc_codes,
        service_count: n,
    };
    Some((tx, len, pending))
}

pub fn authentication2_response_for(
    request: &[u8],
    profile: &CardProfile,
    system: &SystemProfile,
    pending: &PendingAuth,
) -> Option<([u8; MAX_FRAME], usize, SecureSession)> {
    let payload = request_payload(request, CMD_AUTHENTICATION2)?;
    if payload.len() != 1 + 8 + 8 { return None; }
    if payload[1..9] != profile.idm { return None; }
    let mut challenge2b = [0u8; 8];
    challenge2b.copy_from_slice(&payload[9..17]);
    let ctx = DesAuthContext { alpha: pending.alpha, beta: pending.beta, l: pending.l };
    let random2 = ctx.decrypt_c2b(&challenge2b);
    if !constant_time_eq(&random2, &pending.random2) {
        return None;
    }

    // Build Auth2 plaintext: TN(2 LE) + TID(6 = R1[2..8]) + IDi(8) + PMi(8) = 24 bytes
    let tn: u16 = 0x0001;
    let mut plain = [0u8; 24];
    plain[0..2].copy_from_slice(&tn.to_le_bytes());
    plain[2..8].copy_from_slice(&pending.random1[2..8]);
    plain[8..16].copy_from_slice(&system.idi);
    plain[16..24].copy_from_slice(&system.pmi);
    // pad to 8-byte boundary (already 24) and append MAC, then encrypt with session key (random2)
    let mac = des_mac(RES_AUTHENTICATION2, &plain);
    let mut payload_with_mac = [0u8; 32];
    payload_with_mac[0..24].copy_from_slice(&plain);
    payload_with_mac[24..32].copy_from_slice(&mac);
    let mut enc = [0u8; 32];
    let iv = [0u8; 8];
    des_cbc_encrypt(&pending.random2, &iv, &payload_with_mac, &mut enc)?;
    let (tx, len) = write_frame_no_idm(RES_AUTHENTICATION2, &enc)?;
    let mut tid = [0u8; 6];
    tid.copy_from_slice(&pending.random1[2..8]);
    let session = SecureSession {
        system_code: pending.system_code,
        tn,
        tid,
        key: pending.random2,
        service_codes: pending.service_codes,
        service_count: pending.service_count,
    };
    Some((tx, len, session))
}


pub fn read_secure_response_for(
    request: &[u8],
    profile: &CardProfile,
    session: &mut SecureSession,
) -> Option<([u8; MAX_FRAME], usize)> {
    // simplified: parse inner as block_count + block_list
    if request.len() < 6 || request[0] != 0xB2 || request[1] != 0x4D || request[3] != CMD_READ { return None; }
    let length = request[2] as usize;
    if length + 4 != request.len() { return None; }
    let enc = &request[4..request.len() - 2];
    if enc.len() % 8 != 0 || enc.len() < 16 { return None; }
    let mut dec = [0u8; 256];
    let iv = [0u8; 8];
    des_cbc_decrypt(&session.key, &iv, enc, &mut dec[..enc.len()])?;
    let mac_off = enc.len() - 8;
    let mac = des_mac(CMD_READ, &dec[..mac_off]);
    if !constant_time_eq(&mac, &dec[mac_off..enc.len()]) { return None; }
    if mac_off < 9 { return None; }
    if !constant_time_eq(&dec[2..8], &session.tid) { return None; }
    let tn = u16::from_le_bytes([dec[0], dec[1]]);
    if tn <= session.tn { return None; }
    let inner = &dec[8..mac_off];
    if inner.is_empty() { return None; }
    let block_count = inner[0] as usize;
    if block_count == 0 || block_count > MAX_BLOCKS { return None; }
    // parse block list
    let mut blocks = [(0usize, 0u16); MAX_BLOCKS];
    let mut cursor = 1usize;
    for i in 0..block_count {
        let d0 = *inner.get(cursor)?;
        let service_order = (d0 & 0x0f) as usize;
        let access_mode = (d0 >> 4) & 0x07;
        if access_mode != 0 { return None; }
        let (bn, elen) = if d0 & 0x80 != 0 { (u16::from(*inner.get(cursor+1)?), 2) } else { (u16::from_le_bytes([*inner.get(cursor+1)?, *inner.get(cursor+2)?]), 3) };
        if service_order >= session.service_count { return None; }
        blocks[i] = (service_order, bn);
        cursor += elen;
    }
    if cursor > inner.len() { return None; }

    let system = profile.systems.iter().find(|s| s.code == session.system_code)?;
    let mut plain = [0u8; 256];
    // TN+1, TID, status1,status2,block_count,data
    let resp_tn = tn.wrapping_add(1);
    plain[0..2].copy_from_slice(&resp_tn.to_le_bytes());
    plain[2..8].copy_from_slice(&session.tid);
    plain[8] = 0x00;
    plain[9] = 0x00;
    plain[10] = block_count as u8;
    let mut out_off = 11usize;
    for i in 0..block_count {
        let (so, bn) = blocks[i];
        let sc = session.service_codes[so];
        let service = system.services.iter().find(|s| s.code == sc)?;
        let block = service.blocks.get(bn as usize)?;
        plain[out_off..out_off + BLOCK_SIZE].copy_from_slice(block);
        out_off += BLOCK_SIZE;
    }
    // pad to 8
    let mut padded_len = out_off;
    while padded_len % 8 != 0 { plain[padded_len] = 0x00; padded_len += 1; }
    let mac = des_mac(RES_READ, &plain[..padded_len]);
    plain[padded_len..padded_len+8].copy_from_slice(&mac);
    let msg_len = padded_len + 8;
    let mut enc_out = [0u8; 256];
    des_cbc_encrypt(&session.key, &iv, &plain[..msg_len], &mut enc_out[..msg_len])?;
    session.tn = resp_tn;
    write_frame_no_idm(RES_READ, &enc_out[..msg_len])
}

pub fn write_secure_response_for(
    request: &[u8],
    profile: &mut CardProfile,
    session: &mut SecureSession,
) -> Option<([u8; MAX_FRAME], usize)> {
    if request.len() < 6 || request[0] != 0xB2 || request[1] != 0x4D || request[3] != CMD_WRITE { return None; }
    let length = request[2] as usize;
    if length + 4 != request.len() { return None; }
    let enc = &request[4..request.len() - 2];
    if enc.len() % 8 != 0 || enc.len() < 16 { return None; }
    let mut dec = [0u8; 256];
    let iv = [0u8; 8];
    des_cbc_decrypt(&session.key, &iv, enc, &mut dec[..enc.len()])?;
    let mac_off = enc.len() - 8;
    let mac = des_mac(CMD_WRITE, &dec[..mac_off]);
    if !constant_time_eq(&mac, &dec[mac_off..enc.len()]) { return None; }
    if mac_off < 9 { return None; }
    if !constant_time_eq(&dec[2..8], &session.tid) { return None; }
    let tn = u16::from_le_bytes([dec[0], dec[1]]);
    if tn <= session.tn { return None; }
    let inner = &dec[8..mac_off];
    if inner.is_empty() { return None; }
    let block_count = inner[0] as usize;
    if block_count == 0 || block_count > MAX_BLOCKS { return None; }
    let mut blocks = [(0usize, 0u16); MAX_BLOCKS];
    let mut cursor = 1usize;
    for i in 0..block_count {
        let d0 = *inner.get(cursor)?;
        let service_order = (d0 & 0x0f) as usize;
        let access_mode = (d0 >> 4) & 0x07;
        if access_mode != 0 { return None; }
        let (bn, elen) = if d0 & 0x80 != 0 { (u16::from(*inner.get(cursor+1)?), 2) } else { (u16::from_le_bytes([*inner.get(cursor+1)?, *inner.get(cursor+2)?]), 3) };
        if service_order >= session.service_count { return None; }
        blocks[i] = (service_order, bn);
        cursor += elen;
    }
    let data_end = cursor + BLOCK_SIZE * block_count;
    if data_end > inner.len() { return None; }
    let system_code = session.system_code;
    let system = profile.systems.iter_mut().find(|s| s.code == system_code)?;
    for i in 0..block_count {
        let (so, bn) = blocks[i];
        let sc = session.service_codes[so];
        let service = system.services.iter_mut().find(|s| s.code == sc)?;
        let dst = service.blocks.get_mut(bn as usize)?;
        let off = cursor + i * BLOCK_SIZE;
        dst.copy_from_slice(&inner[off..off + BLOCK_SIZE]);
    }
    let resp_tn = tn.wrapping_add(1);
    let mut plain = [0u8; 64];
    plain[0..2].copy_from_slice(&resp_tn.to_le_bytes());
    plain[2..8].copy_from_slice(&session.tid);
    plain[8] = 0x00;
    plain[9] = 0x00;
    let mut padded_len = 10usize;
    while padded_len % 8 != 0 { plain[padded_len] = 0x00; padded_len += 1; }
    let mac = des_mac(RES_WRITE, &plain[..padded_len]);
    plain[padded_len..padded_len+8].copy_from_slice(&mac);
    let msg_len = padded_len + 8;
    let mut enc_out = [0u8; 64];
    des_cbc_encrypt(&session.key, &iv, &plain[..msg_len], &mut enc_out[..msg_len])?;
    session.tn = resp_tn;
    write_frame_no_idm(RES_WRITE, &enc_out[..msg_len])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{TARGET_PREAMBLE, TARGET_TRAILER, request_payload};
    use crate::profile::{AreaProfile, CardProfile, PROFILE_VERSION, ServiceProfile, SystemProfile};
    use heapless::Vec;
    use crate::test_support::{target_data, target_request};

    fn make_profile() -> CardProfile {
        let mut system = SystemProfile { code: 0x8918, areas: Vec::new(), services: Vec::new(), system_key: [0x10;8], idi: [0xA1;8], pmi: [0xB2;8] };
        system.areas.push(AreaProfile { code: 0x0000, end_service_code: 0xFFFF, key: [0x20;8] }).unwrap();
        let mut svc = ServiceProfile { code: 0x100B, attribute: 0x0B, key_version: 0x0001, blocks: Vec::new(), key: [0x30;8] };
        svc.blocks.push([0x11;16]).unwrap();
        system.services.push(svc).unwrap();
        let mut systems = Vec::new();
        systems.push(system).unwrap();
        CardProfile { version: PROFILE_VERSION, idm: crate::target::TARGET_IDM, pmm: crate::target::TARGET_PMM, slot_offset:0, pwm:0, systems }
    }

    #[test]
    fn auth1_auth2_round_trip_and_secure_read() {
        let profile = make_profile();
        let system = profile.systems[0].clone();
        // build auth1 request: idm + area_count(1) + area(0000) + service_count(1) + service(100B) + challenge1A(8)
        let mut extra = [0u8; 1+2+1+2+8];
        extra[0]=1; extra[1]=0x00; extra[2]=0x00; // area 0000
        extra[3]=1; extra[4]=0x0B; extra[5]=0x10; // service 100B LE
        let challenge1a = [0x55u8;8];
        extra[6..14].copy_from_slice(&challenge1a);
        let req = target_request(CMD_AUTHENTICATION1, &target_data(&extra));
        let random2 = [0x66u8;8];
        let (resp, len, pending) = authentication1_response_for(&req, &profile, &system, random2).unwrap();
        let body = request_payload(&resp[TARGET_PREAMBLE..len-TARGET_TRAILER], RES_AUTHENTICATION1).unwrap();
        // verify challenge1B decrypts to random1 and challenge2A decrypts to random2
        let mut c1b=[0u8;8]; c1b.copy_from_slice(&body[9..17]);
        let mut c2a=[0u8;8]; c2a.copy_from_slice(&body[17..25]);
        let ctx = DesAuthContext { alpha: pending.alpha, beta: pending.beta, l: pending.l };
        assert_eq!(ctx.decrypt_c1b(&c1b), pending.random1);
        assert_eq!(ctx.decrypt_c2a(&c2a), random2);

        // auth2
        let challenge2b = ctx.encrypt_c2b(&random2);
        let req2 = target_request(CMD_AUTHENTICATION2, &target_data(&challenge2b));
        let (resp2, _len2, session) = authentication2_response_for(&req2, &profile, &system, &pending).unwrap();
        // response is no-IDm encrypted frame
        assert_eq!(resp2[TARGET_PREAMBLE+3], RES_AUTHENTICATION2);
        let frame_len = resp2[TARGET_PREAMBLE+2] as usize;
        let enc_len = frame_len - 3; // cmd + data + crc => data = frame_len-3
        let enc = &resp2[TARGET_PREAMBLE+4..TARGET_PREAMBLE+4+enc_len];
        let mut dec=[0u8;32];
        des_cbc_decrypt(&session.key, &[0u8;8], enc, &mut dec[..enc.len()]).unwrap();
        assert_eq!(&dec[2..8], &pending.random1[2..8]); // TID
        assert_eq!(&dec[8..16], &system.idi);
        assert_eq!(&dec[16..24], &system.pmi);
    }

    fn make_secure_frame(cmd: u8, session: &SecureSession, tn: u16, inner: &[u8]) -> std::vec::Vec<u8> {
        let mut plain = [0u8; 256];
        plain[0..2].copy_from_slice(&tn.to_le_bytes());
        plain[2..8].copy_from_slice(&session.tid);
        plain[8..8+inner.len()].copy_from_slice(inner);
        let mut padded_len = 8 + inner.len();
        while padded_len % 8 != 0 { plain[padded_len] = 0; padded_len += 1; }
        let mac = des_mac(cmd, &plain[..padded_len]);
        plain[padded_len..padded_len+8].copy_from_slice(&mac);
        let msg_len = padded_len + 8;
        let mut enc = [0u8; 256];
        des_cbc_encrypt(&session.key, &[0u8;8], &plain[..msg_len], &mut enc[..msg_len]).unwrap();
        let mut frame = std::vec![0xB2, 0x4D, (2 + msg_len) as u8, cmd];
        frame.extend_from_slice(&enc[..msg_len]);
        let crc = crate::crc::crc16_xmodem(&frame[2..]);
        frame.extend_from_slice(&crc.to_be_bytes());
        frame
    }

    fn decrypt_response(cmd_resp: u8, session_key: &[u8;8], frame: &[u8], _len: usize) -> std::vec::Vec<u8> {
        let frame_len = frame[TARGET_PREAMBLE+2] as usize;
        let enc_len = frame_len - 3;
        let enc = &frame[TARGET_PREAMBLE+4..TARGET_PREAMBLE+4+enc_len];
        let mut dec = std::vec![0u8; enc.len()];
        des_cbc_decrypt(session_key, &[0u8;8], enc, &mut dec).unwrap();
        let mac_off = dec.len() - 8;
        let mac = des_mac(cmd_resp, &dec[..mac_off]);
        assert!(constant_time_eq(&mac, &dec[mac_off..]));
        dec[..mac_off].to_vec()
    }

    #[test]
    fn secure_read_rejects_bad_mac_or_stale_tn() {
        let profile = make_profile();
        let system = profile.systems[0].clone();
        let mut extra = [0u8; 1+2+1+2+8];
        extra[0]=1; extra[1]=0x00; extra[2]=0x00; extra[3]=1; extra[4]=0x0B; extra[5]=0x10;
        extra[6..14].copy_from_slice(&[0x55u8;8]);
        let req = target_request(CMD_AUTHENTICATION1, &target_data(&extra));
        let random2=[0x66u8;8];
        let (_r,_l,pending)=authentication1_response_for(&req,&profile,&system,random2).unwrap();
        let challenge2b = DesAuthContext{alpha:pending.alpha,beta:pending.beta,l:pending.l}.encrypt_c2b(&random2);
        let req2 = target_request(CMD_AUTHENTICATION2, &target_data(&challenge2b));
        let (_r2,_l2,mut session)=authentication2_response_for(&req2,&profile,&system,&pending).unwrap();

        let inner = [0x01u8, 0x80, 0x00];
        // stale TN is rejected
        let bad_tn = make_secure_frame(CMD_READ, &session, 1, &inner);
        assert!(read_secure_response_for(&bad_tn,&profile,&mut session).is_none());

        // bad MAC is rejected
        let mut bad_mac = make_secure_frame(CMD_READ, &session, 2, &inner);
        let last = bad_mac.len()-3;
        bad_mac[last] ^= 0xFF;
        assert!(read_secure_response_for(&bad_mac,&profile,&mut session).is_none());
    }

    #[test]
    fn auth_fixed_vector_from_8918_key_material() {
        // Keys from data/felica-keys/8918.jsonl (real card key material).
        // IDm is the observed card IDm from docs/for-ai-agents/felica-capture.md / live reads.
        let idm = [0x01,0x13,0x03,0x00,0xE2,0x23,0x26,0x03];
        let system_key = [0x15,0xD0,0xAD,0xE3,0xF7,0x2F,0x7A,0x16]; // node 0000
        let area_key = [0x15,0xD0,0xAD,0xE3,0xF7,0x2F,0x7A,0x16];
        let svc_key = [0x3E,0xA4,0xF2,0xEF,0xB5,0x91,0xAE,0x29]; // node 1008
        let group = derive_group_key(&system_key, &[area_key]);
        let user = derive_user_key(&group, &[svc_key]);
        assert_eq!(group, [0x8F,0x89,0xF0,0x0E,0x74,0x3C,0x4B,0x26]);
        assert_eq!(user, [0xA0,0x81,0x00,0x9A,0x1E,0x9F,0x53,0x58]);

        let ctx = DesAuthContext::new(&idm, &group, &user);
        let r1 = [0x11,0x22,0x33,0x44,0x55,0x66,0x77,0x88];
        let r2 = [0x88,0x77,0x66,0x55,0x44,0x33,0x22,0x11];
        let c1a = ctx.encrypt_c1a(&r1);
        let c1b = ctx.encrypt_c1b(&r1);
        let c2a = ctx.encrypt_c2a(&r2);
        let c2b = ctx.encrypt_c2b(&r2);
        assert_eq!(c1a, [0x6D,0xB9,0x43,0x6A,0x31,0xDB,0xD9,0xFA]);
        assert_eq!(c1b, [0xB3,0x19,0x5F,0xC3,0xBC,0x6B,0x90,0x54]);
        assert_eq!(c2a, [0x06,0x44,0xC2,0x97,0xFE,0x70,0xE0,0x22]);
        assert_eq!(c2b, [0x76,0xF1,0xD3,0x7E,0xB7,0xD1,0x20,0xDA]);
        assert_eq!(ctx.decrypt_c1a(&c1a), r1);
        assert_eq!(ctx.decrypt_c1b(&c1b), r1);
        assert_eq!(ctx.decrypt_c2a(&c2a), r2);
        assert_eq!(ctx.decrypt_c2b(&c2b), r2);
    }

    #[test]
    fn secure_read_write_round_trip_updates_profile() {
        let mut profile = make_profile();
        let system = profile.systems[0].clone();
        let mut extra = [0u8; 1+2+1+2+8];
        extra[0]=1; extra[1]=0x00; extra[2]=0x00; extra[3]=1; extra[4]=0x0B; extra[5]=0x10;
        extra[6..14].copy_from_slice(&[0x55u8;8]);
        let req = target_request(CMD_AUTHENTICATION1, &target_data(&extra));
        let random2=[0x66u8;8];
        let (_r,_l,pending)=authentication1_response_for(&req,&profile,&system,random2).unwrap();
        let challenge2b = DesAuthContext{alpha:pending.alpha,beta:pending.beta,l:pending.l}.encrypt_c2b(&random2);
        let req2 = target_request(CMD_AUTHENTICATION2, &target_data(&challenge2b));
        let (_r2,_l2,mut session)=authentication2_response_for(&req2,&profile,&system,&pending).unwrap();

        // Read block 0 (service order 0 -> 100B)
        let inner = [0x01u8, 0x80, 0x00];
        let read_req = make_secure_frame(CMD_READ, &session, 2, &inner);
        let (resp, len) = read_secure_response_for(&read_req, &profile, &mut session).unwrap();
        let plain = decrypt_response(RES_READ, &session.key, &resp, len);
        assert_eq!(u16::from_le_bytes([plain[0],plain[1]]), 3); // TN+1
        assert_eq!(&plain[2..8], &session.tid);
        assert_eq!(&plain[8..11], &[0x00,0x00,0x01]); // status ok, block count 1
        assert_eq!(&plain[11..27], &[0x11u8;16]);

        // Write block 0
        let mut win = [0u8; 3+16];
        win[0]=0x01; win[1]=0x80; win[2]=0x00; win[3..19].copy_from_slice(&[0x22u8;16]);
        let write_req = make_secure_frame(CMD_WRITE, &session, 4, &win);
        let (wresp,wlen)=write_secure_response_for(&write_req,&mut profile,&mut session).unwrap();
        let wplain = decrypt_response(RES_WRITE, &session.key, &wresp, wlen);
        assert_eq!(u16::from_le_bytes([wplain[0],wplain[1]]), 5);
        assert_eq!(&wplain[8..10], &[0x00,0x00]);
        let block = profile.system(0x8918).unwrap().service(0x100B).unwrap().blocks[0];
        assert_eq!(block, [0x22u8;16]);

        // Read back updated block
        let read_req2 = make_secure_frame(CMD_READ, &session, 6, &inner);
        let (resp2,len2)=read_secure_response_for(&read_req2,&profile,&mut session).unwrap();
        let plain2 = decrypt_response(RES_READ, &session.key, &resp2, len2);
        assert_eq!(u16::from_le_bytes([plain2[0],plain2[1]]), 7);
        assert_eq!(&plain2[11..27], &[0x22u8;16]);
    }
}
