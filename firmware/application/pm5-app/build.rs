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

        let mut system_key_version: u16 = 0x0001;
        let mut system_key: Vec<u8> = vec![0u8; 8];
        let mut area_lines = String::new();
        let mut service_lines = String::new();
        let mut area_count = 0usize;
        let mut service_count = 0usize;

        for node in nodes {
            match node["type"].as_str().expect("node type") {
                "system" => {
                    let code = node["code"].as_str().map(parse_hex_u16).unwrap_or(0xFFFF);
                    assert_eq!(code, 0xFFFF, "system node code must be 0xFFFF");
                    system_key_version = node["key_version"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0x0001);
                    system_key = key_bytes(&node["key"]);
                }
                "area" => {
                    let code = hex_u16(&node["code"]);
                    let end = hex_u16(&node["end"]);
                    let key_version = node["key_version"]
                        .as_str()
                        .map(parse_hex_u16)
                        .unwrap_or(0x0001);
                    let key = key_bytes(&node["key"]);
                    area_lines.push_str("        let _ = system.areas.push(pm5_felica::AreaProfile {\n");
                    writeln!(area_lines, "            area_code: 0x{code:04X},").unwrap();
                    writeln!(area_lines, "            end_service_code: 0x{end:04X},").unwrap();
                    writeln!(area_lines, "            key_version: 0x{key_version:04X},").unwrap();
                    writeln!(area_lines, "            key: hex!(\"{}\"),", hex_string(&key)).unwrap();
                    area_lines.push_str("        });\n");
                    area_count += 1;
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
                    service_lines.push_str("        {\n");
                    service_lines.push_str(
                        "            let mut blocks: heapless::Vec<[u8; 16], 16> = heapless::Vec::new();\n",
                    );
                    for block in blocks {
                        let bytes = hex_bytes(block);
                        assert_eq!(
                            bytes.len(),
                            16,
                            "block must be 16 bytes in service {code:04X}"
                        );
                        writeln!(
                            service_lines,
                            "            let _ = blocks.push(hex!(\"{}\"));",
                            hex_string(&bytes)
                        )
                        .unwrap();
                    }
                    service_lines.push_str(
                        "            let _ = system.services.push(pm5_felica::ServiceProfile {\n",
                    );
                    writeln!(service_lines, "                service_code: 0x{code:04X},").unwrap();
                    writeln!(service_lines, "                attribute: 0x{attribute:02X},").unwrap();
                    writeln!(service_lines, "                key_version: 0x{key_version:04X},").unwrap();
                    writeln!(service_lines, "                key: hex!(\"{}\"),", hex_string(&key)).unwrap();
                    service_lines.push_str("                blocks,\n");
                    service_lines.push_str("            });\n");
                    service_lines.push_str("        }\n");
                    service_count += 1;
                }
                other => panic!("unknown node type: {other}"),
            }
        }
        assert!(
            area_count <= 32,
            "too many areas in system {system_code:04X}: {area_count}"
        );
        assert!(
            service_count <= 32,
            "too many services in system {system_code:04X}: {service_count}"
        );

        source.push_str("    {\n");
        source.push_str("        let mut system = pm5_felica::SystemProfile {\n");
        writeln!(source, "            system_code: 0x{system_code:04X},").unwrap();
        writeln!(source, "            system_key_version: 0x{system_key_version:04X},").unwrap();
        writeln!(source, "            system_key: hex!(\"{}\"),", hex_string(&system_key)).unwrap();
        source.push_str("            areas: heapless::Vec::new(),\n");
        source.push_str("            services: heapless::Vec::new(),\n");
        source.push_str("        };\n");
        source.push_str(&area_lines);
        source.push_str(&service_lines);
        source.push_str("        let _ = profile.systems.push(system);\n");
        source.push_str("    }\n");
    }

    source.push_str("    profile\n");
    source.push_str("}\n");
    source
}

fn hex_bytes(value: &serde_json::Value) -> Vec<u8> {
    if let Some(s) = value.as_str() {
        return decode_hex(s);
    }
    let arr = value.as_array().expect("hex bytes array/string");
    arr.iter()
        .map(|v| u8::try_from(v.as_u64().expect("byte")).expect("byte fits u8"))
        .collect()
}

fn hex_u16(value: &serde_json::Value) -> u16 {
    if let Some(s) = value.as_str() {
        return parse_hex_u16(s);
    }
    u16::try_from(value.as_u64().expect("u16")).expect("u16")
}

fn key_bytes(value: &serde_json::Value) -> Vec<u8> {
    if value.is_null() {
        return vec![0u8; 8];
    }
    let bytes = hex_bytes(value);
    assert_eq!(bytes.len(), 8, "DES key must be 8 bytes");
    bytes
}

fn parse_hex_u16(s: &str) -> u16 {
    let s = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u16::from_str_radix(s, 16).expect("hex u16")
}

fn decode_hex(s: &str) -> Vec<u8> {
    let mut s = s.trim().to_string();
    if s.starts_with("0x") || s.starts_with("0X") {
        s = s[2..].to_string();
    }
    if s.len() % 2 != 0 {
        s.insert(0, '0');
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let b = u8::from_str_radix(std::str::from_utf8(&bytes[i..i + 2]).unwrap(), 16)
            .expect("hex byte");
        out.push(b);
    }
    out
}

fn hex_string(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02X}");
    }
    s
}
