//! Generates the default card profile from the local, git-ignored JSON dump.
//!
//! The JSON is converted into a `pm5_felica::CardProfile` and written in the
//! stored profile format, so the firmware loads the default card through the
//! same `decode_stored` path as a profile written to flash.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let data = manifest.join("../../../data/felica-keys/card-profile.json");
    println!("cargo:rerun-if-changed={}", data.display());

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let bytes = match fs::read_to_string(&data) {
        Ok(text) => encode_profile(&text),
        Err(_) => Vec::new(),
    };
    fs::write(out.join("student_card.pf"), bytes).expect("write student_card.pf");
}

fn encode_profile(text: &str) -> Vec<u8> {
    let root: serde_json::Value =
        serde_json::from_str(text).expect("parse data/felica-keys/card-profile.json");
    let systems = root["systems"].as_array().expect("systems array");

    const MAX_SYSTEMS: usize = pm5_felica::MAX_SYSTEMS;
    let mut profile_systems: heapless::Vec<pm5_felica::SystemProfile, MAX_SYSTEMS> =
        heapless::Vec::new();
    for system in systems {
        let mut parsed = pm5_felica::SystemProfile {
            code: hex_u16(&system["code"]),
            idm: hex_array8(&system["idm"]),
            pmm: hex_array8(&system["pmm"]),
            nodes: Default::default(),
            blocks: Default::default(),
            system_status: optional_system_status(system.get("system_status")),
        };

        let nodes = system["nodes"].as_array().expect("nodes array");
        for node in nodes {
            let code = hex_u16(&node["code"]);
            let key = optional_key_bytes(&node["key"]);
            let key_version = node["key_version"]
                .as_str()
                .map(parse_hex_u16)
                .unwrap_or(0xFFFF);
            let end_service_code = node.get("end").map_or(0, hex_u16);

            let mut block_start = 0u8;
            let mut block_count = 0u8;
            if let Some(blocks) = node.get("blocks").and_then(|value| value.as_array()) {
                block_start = u8::try_from(parsed.blocks.len()).expect("block start fits in u8");
                for block in blocks {
                    let bytes = hex_bytes(block);
                    assert_eq!(bytes.len(), 16, "block must be 16 bytes in node {code:04X}");
                    let mut data = [0u8; 16];
                    data.copy_from_slice(&bytes);
                    parsed.blocks.push(data).expect("too many blocks in system");
                }
                block_count = u8::try_from(blocks.len()).expect("block count fits in u8");
            }

            let entry = pm5_felica::NodeEntry::from_code(
                code,
                key,
                key_version,
                end_service_code,
                block_start,
                block_count,
            )
            .unwrap_or_else(|| panic!("invalid node code {code:04X}"));
            parsed.nodes.push(entry).expect("too many nodes in system");
        }
        parsed.nodes.sort_unstable_by_key(|node| node.code);
        profile_systems.push(parsed).expect("too many systems");
    }

    let profile = pm5_felica::CardProfile {
        version: pm5_felica::PROFILE_VERSION,
        slot_offset: 0,
        pwm: 0x0400,
        systems: profile_systems,
        product_information: optional_fixed_bytes(root.get("product_information")),
        specification_version: optional_fixed_bytes(root.get("specification_version")),
    };

    let mut buffer = vec![0u8; 0x2_0000];
    let len = pm5_felica::encode_stored(&profile, &mut buffer).expect("encode profile");
    pm5_felica::decode_stored(&buffer[..len]).expect("decode encoded profile");
    buffer.truncate(len);
    buffer
}

fn hex_array8(value: &serde_json::Value) -> [u8; 8] {
    let bytes = hex_bytes(value);
    assert_eq!(bytes.len(), 8, "value must be 8 bytes");
    let mut out = [0u8; 8];
    out.copy_from_slice(&bytes);
    out
}

fn hex_bytes(value: &serde_json::Value) -> Vec<u8> {
    let text = strip_hex_prefix(value.as_str().expect("hex string"));
    assert!(text.len() % 2 == 0, "odd hex length: {text}");
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).expect("hex byte"))
        .collect()
}

fn optional_fixed_bytes<const N: usize>(
    value: Option<&serde_json::Value>,
) -> Option<heapless::Vec<u8, N>> {
    let value = value?;
    let bytes = hex_bytes(value);
    let mut out = heapless::Vec::new();
    out.extend_from_slice(&bytes)
        .expect("extended information field too long");
    Some(out)
}

fn optional_system_status(value: Option<&serde_json::Value>) -> Option<pm5_felica::SystemStatus> {
    let value = value?;
    let flag = hex_bytes(&value["flag"]);
    assert_eq!(flag.len(), 1, "system_status flag must be one byte");
    Some(pm5_felica::SystemStatus {
        flag: flag[0],
        data: optional_fixed_bytes(Some(&value["data"]))
            .expect("system_status data"),
    })
}

fn optional_key_bytes(value: &serde_json::Value) -> [u8; 8] {
    let Some(text) = value.as_str() else {
        return [0u8; 8];
    };
    let bytes = hex_bytes(&serde_json::Value::String(text.to_string()));
    assert_eq!(bytes.len(), 8, "key must be 8 bytes");
    let mut out = [0u8; 8];
    out.copy_from_slice(&bytes);
    out
}

fn hex_u16(value: &serde_json::Value) -> u16 {
    parse_hex_u16(value.as_str().expect("hex string"))
}

fn parse_hex_u16(text: &str) -> u16 {
    u16::from_str_radix(strip_hex_prefix(text), 16).expect("hex u16")
}

fn strip_hex_prefix(text: &str) -> &str {
    text.strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text)
}
