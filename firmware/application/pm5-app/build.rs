//! Generates the default card profile from the local, git-ignored JSON dump.
//!
//! The profile types and protocol live in `pm5-felica`; the concrete default
//! card data belongs to the PM5 application, so it is generated here.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let data = manifest.join("../../../data/felica-keys/card-profile.json");
    println!("cargo:rerun-if-changed={}", data.display());

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let source = match fs::read_to_string(&data) {
        Ok(text) => generate(&text),
        Err(_) => fallback(),
    };
    fs::write(out.join("student_card.rs"), source).expect("write student_card.rs");
}

fn fallback() -> String {
    "pub(crate) fn student_card() -> pm5_felica::CardProfile {\n    crate::default_profile::test_profile()\n}\n".to_string()
}

fn generate(text: &str) -> String {
    let root: serde_json::Value =
        serde_json::from_str(text).expect("parse data/felica-keys/card-profile.json");
    let idm = hex_bytes(&root["idm"]);
    let pmm = hex_bytes(&root["pmm"]);
    assert_eq!(idm.len(), 8, "idm must be 8 bytes");
    assert_eq!(pmm.len(), 8, "pmm must be 8 bytes");

    let systems = root["systems"].as_array().expect("systems array");
    assert!(systems.len() <= 2, "too many systems: {}", systems.len());

    let mut source = String::new();
    source.push_str("#[allow(unused_mut)]\n");
    source.push_str("pub(crate) fn student_card() -> pm5_felica::CardProfile {\n");
    source.push_str("    let mut profile = pm5_felica::CardProfile {\n");
    source.push_str("        version: pm5_felica::PROFILE_VERSION,\n");
    writeln!(source, "        idm: hex!(\"{}\"),", hex_string(&idm)).unwrap();
    writeln!(source, "        pmm: hex!(\"{}\"),", hex_string(&pmm)).unwrap();
    source.push_str("        slot_offset: 0,\n");
    source.push_str("        pwm: 0x0400,\n");
    source.push_str("        systems: heapless::Vec::new(),\n");
    source.push_str("    };\n");

    for system in systems {
        let system_code = hex_u16(&system["code"]);
        let nodes = system["nodes"].as_array().expect("nodes array");
        assert!(
            nodes.len() <= 40,
            "too many nodes in system {system_code:04X}: {}",
            nodes.len()
        );

        source.push_str("    {\n");
        source.push_str("        let mut system = pm5_felica::SystemProfile {\n");
        writeln!(source, "            code: 0x{system_code:04X},").unwrap();
        source.push_str("            nodes: heapless::Vec::new(),\n");
        source.push_str("        };\n");

        for node in nodes {
            match node["type"].as_str().expect("node type") {
                "system" => {
                    let code = node["code"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0xFFFF);
                    assert_eq!(code, 0xFFFF, "system node code must be 0xFFFF");
                    let key_version = node["key_version"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0x0001);
                    let key = key_bytes(&node["key"]);
                    source.push_str("        let _ = system.nodes.push(pm5_felica::NodeProfile::System {\n");
                    writeln!(source, "            code: 0x{code:04X},").unwrap();
                    writeln!(source, "            key_version: 0x{key_version:04X},").unwrap();
                    writeln!(source, "            key: hex!(\"{}\"),", hex_string(&key)).unwrap();
                    source.push_str("        });\n");
                }
                "area" => {
                    let code = hex_u16(&node["code"]);
                    let end = hex_u16(&node["end"]);
                    let key_version = node["key_version"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0x0001);
                    let key = key_bytes(&node["key"]);
                    source.push_str("        let _ = system.nodes.push(pm5_felica::NodeProfile::Area {\n");
                    writeln!(source, "            code: 0x{code:04X},").unwrap();
                    writeln!(source, "            end_service_code: 0x{end:04X},").unwrap();
                    writeln!(source, "            key_version: 0x{key_version:04X},").unwrap();
                    writeln!(source, "            key: hex!(\"{}\"),", hex_string(&key)).unwrap();
                    source.push_str("        });\n");
                }
                "service" => {
                    let code = hex_u16(&node["code"]);
                    let attribute = node["attr"].as_str().map(parse_hex_u16).unwrap_or(0) as u8;
                    let key_version = node["key_version"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0xFFFF);
                    let key = key_bytes(&node["key"]);
                    let blocks = node["blocks"].as_array().expect("blocks array");
                    assert!(
                        blocks.len() <= 16,
                        "too many blocks in service {code:04X}: {}",
                        blocks.len()
                    );
                    source.push_str("        {\n");
                    source.push_str("            let mut blocks: heapless::Vec<[u8; 16], 16> = heapless::Vec::new();\n");
                    for block in blocks {
                        let bytes = hex_bytes(block);
                        assert_eq!(bytes.len(), 16, "block must be 16 bytes in service {code:04X}");
                        writeln!(
                            source,
                            "            let _ = blocks.push(hex!(\"{}\"));",
                            hex_string(&bytes)
                        )
                        .unwrap();
                    }
                    source.push_str("            let _ = system.nodes.push(pm5_felica::NodeProfile::Service {\n");
                    writeln!(source, "                code: 0x{code:04X},").unwrap();
                    writeln!(source, "                attribute: 0x{attribute:02X},").unwrap();
                    writeln!(source, "                key_version: 0x{key_version:04X},").unwrap();
                    writeln!(source, "                key: hex!(\"{}\"),", hex_string(&key)).unwrap();
                    source.push_str("                blocks,\n");
                    source.push_str("            });\n");
                    source.push_str("        }\n");
                }
                other => panic!("unknown node type: {other}"),
            }
        }

        source.push_str("        let _ = profile.systems.push(system);\n");
        source.push_str("    }\n");
    }

    source.push_str("    profile\n}\n");
    source
}

fn hex_bytes(value: &serde_json::Value) -> Vec<u8> {
    let text = strip_hex_prefix(value.as_str().expect("hex string"));
    assert!(text.len() % 2 == 0, "odd hex length: {text}");
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).expect("hex byte"))
        .collect()
}

fn key_bytes(value: &serde_json::Value) -> [u8; 8] {
    let bytes = hex_bytes(value);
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

fn hex_string(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
