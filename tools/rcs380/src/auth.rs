//! Read-only authenticated dump using the JSONL key store.
//!
//! This tool calls Authentication1/2 and secure Read only. Do not add Write,
//! Register, Change, or Set commands here: a write would modify the card.

use std::error::Error;
use std::path::Path;

use felica::felica_standard::{BlockListElement, FelicaStandard};
use felica::{FelicaDriver, KeyStore, ResolvedNodeKeys, SearchServiceCodeResult, ServiceCode};

use crate::reader::open_device;

/// Maximum blocks probed per service.
const MAX_PROBE_BLOCKS: u16 = 16;

/// `(area_code, end_service_code)` pairs and services found by `enumerate`.
type EnumeratedServices = (Vec<(u16, u16)>, Vec<ServiceCode>);

/// Polls the card, authenticates every keyed service with the keys in
/// `keys_dir`, and prints the readable blocks.
pub(crate) fn dump(keys_dir: &str) -> Result<(), Box<dyn Error>> {
    let keys_dir = Path::new(keys_dir);
    let mut device = open_device()?;

    let (idm, system_codes) = {
        let (mut felica, polled) =
            FelicaStandard::polling(&mut device, "212F", 0xFFFF, 0x00, 0x00)?;
        println!("idm={}", hex::encode(&polled.idm));
        println!("pmm={}", hex::encode(&polled.pmm));
        (polled.idm, felica.request_system_code()?)
    };

    for system_code in system_codes {
        let path = keys_dir.join(format!("{system_code:04x}.jsonl"));
        if !path.exists() {
            println!("system=0x{system_code:04X} no_key_file");
            continue;
        }

        let loaded = KeyStore::from_jsonl_path(&path)?;
        for warning in &loaded.warnings {
            eprintln!("key warning: line {}: {}", warning.line, warning.message);
        }
        let Some(keys) = loaded.store.resolve(system_code, &idm) else {
            println!("system=0x{system_code:04X} no_keys_for_idm");
            continue;
        };

        println!("system=0x{system_code:04X}");
        let (mut system, _) =
            FelicaStandard::polling(&mut device, "212F", system_code, 0x00, 0x00)?;

        let (areas, services) = enumerate(&mut system)?;
        for code in services {
            let raw = code.raw();
            if code.is_key_free_service() {
                println!("service=0x{raw:04X} key_free");
                continue;
            }

            let path = area_path_for(raw, &areas);
            println!("service=0x{raw:04X} area_path={path:?}");
            match authenticate_and_read(&mut system, &keys, &path, code) {
                Ok(()) => {}
                Err(err) => println!("auth_error=0x{raw:04X} {err}"),
            }
        }
    }

    Ok(())
}

fn enumerate<D: FelicaDriver + ?Sized>(
    system: &mut FelicaStandard<'_, D>,
) -> Result<EnumeratedServices, Box<dyn Error>> {
    let mut areas = Vec::new();
    let mut services = Vec::new();
    let mut index = 0u16;
    while let Some(entry) = system.search_service_code(index)? {
        match entry {
            SearchServiceCodeResult::Area {
                area_code,
                end_service_code,
            } => areas.push((area_code, end_service_code)),
            SearchServiceCodeResult::Service(code) => services.push(code),
        }
        index += 1;
        if index > 4096 {
            break;
        }
    }
    Ok((areas, services))
}

/// Areas whose declared range covers `service`, in outer-to-inner order.
fn area_path_for(service: u16, areas: &[(u16, u16)]) -> Vec<u16> {
    areas
        .iter()
        .filter(|(start, end)| *start <= service && service <= *end)
        .map(|(start, _)| *start)
        .collect()
}

fn authenticate_and_read<D: FelicaDriver + ?Sized>(
    system: &mut FelicaStandard<'_, D>,
    keys: &ResolvedNodeKeys,
    area_path: &[u16],
    code: ServiceCode,
) -> Result<(), Box<dyn Error>> {
    let mut paths = Vec::new();
    for start in 0..area_path.len() {
        for end in start + 1..=area_path.len() {
            paths.push(area_path[start..end].to_vec());
        }
    }
    paths.sort_by_key(|path| std::cmp::Reverse(path.len()));
    paths.dedup();
    if paths.is_empty() {
        return Err("no area path".into());
    }

    let mut last_error = None;
    for path in paths {
        match system.authenticate_node(keys, &path, &[code], None) {
            Ok(_) => {
                println!("auth=ok path={path:?}");
                for block in 0..MAX_PROBE_BLOCKS {
                    let elements = [BlockListElement::new(block, 0, 0)];
                    match system.read(&elements) {
                        Ok(blocks) => {
                            for data in blocks.iter() {
                                println!(
                                    "block=0x{:04X}:{block} {}",
                                    code.raw(),
                                    hex::encode(data)
                                );
                            }
                        }
                        Err(err) => {
                            if block == 0 {
                                println!("read_error=0x{:04X} block=0 {err}", code.raw());
                            }
                            break;
                        }
                    }
                }
                return Ok(());
            }
            Err(err) => last_error = Some(err),
        }
    }

    Err(last_error
        .expect("at least one area path was attempted")
        .into())
}
