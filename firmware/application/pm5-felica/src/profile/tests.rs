use super::*;

#[test]
fn target_profile_round_trips() {
    let profile = CardProfile::target();
    let mut buffer = [0u8; 4096];
    let len = profile.encode(&mut buffer).unwrap();
    let decoded = CardProfile::decode(&buffer[..len]).unwrap();
    assert_eq!(decoded, profile);
}

#[test]
fn stored_profile_round_trips() {
    let profile = CardProfile::target();
    let mut buffer = [0u8; 4096];
    let len = encode_stored(&profile, &mut buffer).unwrap();
    let decoded = decode_stored(&buffer[..len]).unwrap();
    assert_eq!(decoded, profile);
}

#[test]
fn multi_system_round_trips() {
    let mut profile = CardProfile::target();
    let mut system = SystemProfile {
        code: 0xFE00,
        idm: [0xFE; 8],
        pmm: [0u8; 8],
        nodes: Vec::new(),
        blocks: Vec::new(),
    };
    let _ = system
        .nodes
        .push(NodeEntry::from_code(0x0000, [0; 8], 0x0001, 0xFFFE, 0, 0).unwrap());
    let _ = system.blocks.push([0xAA; BLOCK_SIZE]);
    let _ = system
        .nodes
        .push(NodeEntry::from_code(0x1A8B, [0; 8], 0x0000, 0, 0, 1).unwrap());
    let _ = system
        .nodes
        .push(NodeEntry::from_code(SYSTEM_NODE_CODE, [0; 8], 0x0001, 0, 0, 0).unwrap());
    system.nodes.sort_unstable_by_key(|node| node.code);
    let _ = profile.systems.push(system);

    let mut buffer = [0u8; 4096];
    let len = profile.encode(&mut buffer).unwrap();
    let decoded = CardProfile::decode(&buffer[..len]).unwrap();
    assert_eq!(decoded, profile);
}

#[test]
fn stored_profile_rejects_bad_magic() {
    let profile = CardProfile::target();
    let mut buffer = [0u8; 4096];
    let len = encode_stored(&profile, &mut buffer).unwrap();
    buffer[0] = 0;
    assert!(matches!(
        decode_stored(&buffer[..len]),
        Err(StoreError::BadMagic)
    ));
}

#[test]
fn stored_profile_rejects_bad_crc() {
    let profile = CardProfile::target();
    let mut buffer = [0u8; 4096];
    let len = encode_stored(&profile, &mut buffer).unwrap();
    buffer[len - 1] ^= 0xff;
    assert!(matches!(
        decode_stored(&buffer[..len]),
        Err(StoreError::BadCrc { .. })
    ));
}

#[test]
fn stored_profile_rejects_truncated() {
    let profile = CardProfile::target();
    let mut buffer = [0u8; 4096];
    let len = encode_stored(&profile, &mut buffer).unwrap();
    assert!(matches!(
        decode_stored(&buffer[..len - 1]),
        Err(StoreError::TooShort)
    ));
}
