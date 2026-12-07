//! Default card profile for the PM5 application.
//!
//! `pm5-felica` defines the profile types and the FeliCa protocol. The concrete
//! default card data, including the authentication key vectors when they are
//! added, belongs to the application.

use heapless::Vec;
use hex_literal::hex;
use pm5_felica::{
    CardProfile, NodeEntry, PROFILE_VERSION, SYSTEM_NODE_CODE, SystemProfile, decode_stored,
};

const STUDENT_CARD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/student_card.pf"));

/// Default card profile generated from the local JSON dump by `build.rs`.
pub(crate) fn student_card() -> CardProfile {
    decode_stored(STUDENT_CARD).unwrap_or_else(|_| test_profile())
}

/// Fallback profile used when the local card data is absent.
#[allow(dead_code)]
pub(crate) fn test_profile() -> CardProfile {
    let mut system = SystemProfile {
        code: 0x0123,
        idm: hex!("01 23 45 67 89 ab cd ef"),
        pmm: hex!("00 01 ff ff ff ff ff ff"),
        nodes: Vec::new(),
        blocks: Vec::new(),
        system_status: None,
    };

    for block in [
        hex!("00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f"),
        hex!("10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f"),
        hex!("a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af"),
        hex!("b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf"),
        hex!("c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf"),
        hex!("d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df"),
    ] {
        let _ = system.blocks.push(block);
    }

    let mut nodes = Vec::new();
    let _ = nodes.push(NodeEntry::from_code(SYSTEM_NODE_CODE, [0; 8], 0x0001, 0, 0, 0).unwrap());
    let _ = nodes.push(NodeEntry::from_code(0x0000, [0; 8], 0x0001, 0xFFFE, 0, 0).unwrap());
    let _ = nodes.push(NodeEntry::from_code(0x000B, [0; 8], 0x0000, 0, 0, 2).unwrap());
    let _ = nodes.push(NodeEntry::from_code(0x0009, [0; 8], 0x0000, 0, 2, 4).unwrap());
    nodes.sort_unstable_by_key(|node| node.code);
    system.nodes = nodes;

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
