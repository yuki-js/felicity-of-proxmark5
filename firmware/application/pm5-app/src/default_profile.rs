//! Default card profile for the PM5 application.
//!
//! `pm5-felica` defines the profile types and the FeliCa protocol. The concrete
//! default card data, including the authentication key vectors when they are
//! added, belongs to the application.

use heapless::Vec;
use hex_literal::hex;
use pm5_felica::{AreaNode, CardProfile, Node, PROFILE_VERSION, ServiceNode, SystemNode, SystemProfile};

include!(concat!(env!("OUT_DIR"), "/student_card.rs"));

/// Fallback profile used when the local card data is absent.
#[allow(dead_code)]
pub(crate) fn test_profile() -> CardProfile {
    let mut system = SystemProfile {
        system_code: 0x0123,
        nodes: Vec::new(),
    };
    let _ = system.nodes.push(Node::System(pm5_felica::SystemNode {
        key_version: 0x0001,
        key: [0u8; 8],
    }));
    let _ = system.nodes.push(Node::Area(AreaNode {
        area_code: 0x0000,
        end_service_code: 0xFFFE,
        key_version: 0x0001,
        key: [0u8; 8],
    }));

    let mut read_only_blocks = Vec::new();
    for block in [
        hex!("00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f"),
        hex!("10 11 12 13 14 15 16 17 18 19 1a 1b 1c 1d 1e 1f"),
    ] {
        let _ = read_only_blocks.push(block);
    }
    let _ = system.nodes.push(Node::Service(ServiceNode {
        service_code: 0x000B,
        attribute: 0x0B,
        key_version: 0x0000,
        key: [0u8; 8],
        blocks: read_only_blocks,
    }));

    let mut read_write_blocks = Vec::new();
    for block in [
        hex!("a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 aa ab ac ad ae af"),
        hex!("b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 ba bb bc bd be bf"),
        hex!("c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 ca cb cc cd ce cf"),
        hex!("d0 d1 d2 d3 d4 d5 d6 d7 d8 d9 da db dc dd de df"),
    ] {
        let _ = read_write_blocks.push(block);
    }
    let _ = system.nodes.push(Node::Service(ServiceNode {
        service_code: 0x0009,
        attribute: 0x09,
        key_version: 0x0000,
        key: [0u8; 8],
        blocks: read_write_blocks,
    }));

    let mut systems = Vec::new();
    let _ = systems.push(system);
    CardProfile {
        version: PROFILE_VERSION,
        idm: hex!("01 23 45 67 89 ab cd ef"),
        pmm: hex!("00 01 ff ff ff ff ff ff"),
        slot_offset: 0,
        pwm: 0x0400,
        systems,
    }
}
