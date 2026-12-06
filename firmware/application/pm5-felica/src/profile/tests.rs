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
        nodes: Vec::new(),
    };
    let _ = system.nodes.push(NodeProfile::System {
        code: crate::command::SYSTEM_NODE_CODE,
        key_version: 0x0001,
        key: [0u8; 8],
    });
    let _ = system.nodes.push(NodeProfile::Area {
        code: 0x0000,
        end_service_code: 0xFFFE,
        key_version: 0x0001,
        key: [0u8; 8],
    });
    let mut blocks = Vec::new();
    let _ = blocks.push([0xAA; BLOCK_SIZE]);
    let _ = system.nodes.push(NodeProfile::Service {
        code: 0x1A8B,
        attribute: 0x0B,
        key_version: 0x0000,
        key: [0u8; 8],
        blocks,
    });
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
