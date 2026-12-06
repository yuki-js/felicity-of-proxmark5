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
        let areas = system["areas"].as_array().expect("areas array");
        let services = system["services"].as_array().expect("services array");
        assert!(
            areas.len() <= 24,
            "too many areas in system {system_code:04X}: {}",
            areas.len()
        );
        assert!(
            services.len() <= 24,
            "too many services in system {system_code:04X}: {}",
            services.len()
        );

        source.push_str("    {\n");
        let system_node_key = optional_key_bytes(if system["ffff_key"].is_null() {
            &system["key"]
        } else {
            &system["ffff_key"]
        });
        let system_node_key_version = system["ffff_key_version"]
            .as_str()
            .map(parse_hex_u16)
            .unwrap_or(0x0001);
        source.push_str("        let mut system = pm5_felica::SystemProfile {\n");
        writeln!(source, "            code: 0x{system_code:04X},").unwrap();
        writeln!(
            source,
            "            ffff_key_version: 0x{system_node_key_version:04X},"
        )
        .unwrap();
        writeln!(
            source,
            "            ffff_key: hex!(\"{}\"),",
            hex_string(&system_node_key)
        )
        .unwrap();
        source.push_str("            areas: heapless::Vec::new(),\n");
        source.push_str("            services: heapless::Vec::new(),\n");
        source.push_str("        };\n");

        for area in areas {
            let area_code = hex_u16(&area["code"]);
            let end = hex_u16(&area["end"]);
            let area_key = optional_key_bytes(&area["key"]);
            writeln!(
                source,
                "        let _ = system.areas.push(pm5_felica::AreaProfile {{ code: 0x{area_code:04X}, end_service_code: 0x{end:04X}, key: hex!(\"{}\") }});",
                hex_string(&area_key)
            )
            .unwrap();
        }

        for service in services {
            let service_code = hex_u16(&service["code"]);
            let attribute = service["attr"].as_str().map(parse_hex_u16).unwrap_or(0) as u8;
            let key_version = service["key_version"]
                .as_str()
                .map(parse_hex_u16)
                .unwrap_or(0xFFFF);
            let blocks = service["blocks"].as_array().expect("blocks array");
            assert!(
                blocks.len() <= 16,
                "too many blocks in service {service_code:04X}: {}",
                blocks.len()
            );

            source.push_str("        {\n");
            let service_key = optional_key_bytes(&service["key"]);
            source.push_str("            let mut service = pm5_felica::ServiceProfile {\n");
            writeln!(source, "                code: 0x{service_code:04X},").unwrap();
            writeln!(source, "                attribute: 0x{attribute:02X},").unwrap();
            writeln!(source, "                key_version: 0x{key_version:04X},").unwrap();
            writeln!(
                source,
                "                key: hex!(\"{}\"),",
                hex_string(&service_key)
            )
            .unwrap();
            source.push_str("                blocks: heapless::Vec::new(),\n");
            source.push_str("            };\n");

            for block in blocks {
                let bytes = hex_bytes(block);
                assert_eq!(
                    bytes.len(),
                    16,
                    "block must be 16 bytes in service {service_code:04X}"
                );
                writeln!(
                    source,
                    "            let _ = service.blocks.push(hex!(\"{}\"));",
                    hex_string(&bytes)
                )
                .unwrap();
            }

            source.push_str("            let _ = system.services.push(service);\n");
            source.push_str("        }\n");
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

fn hex_string(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
