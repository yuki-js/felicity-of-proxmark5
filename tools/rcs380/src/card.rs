//! Full card dump for building a default profile.

use std::error::Error;

use felica::felica_standard::{BlockListElement, FelicaStandard};
use felica::{
    FelicaDriver, ReaderPreference, SearchServiceCodeResult, ServiceCode, open_reader,
};

/// Maximum blocks probed per service.
const MAX_PROBE_BLOCKS: u16 = 16;

/// Polls the card, enumerates every system and service, and prints the
/// readable blocks. Encrypted or unreadable services are reported and
/// skipped.
pub(crate) fn dump() -> Result<(), Box<dyn Error>> {
    let mut reader = open_reader(ReaderPreference::ForcePort100)?;

    let system_codes = {
        let (mut felica, polled) =
            FelicaStandard::polling(reader.driver_mut(), "212F", 0xFFFF, 0x00, 0x00)?;
        println!("idm={}", hex::encode(&polled.idm));
        println!("pmm={}", hex::encode(&polled.pmm));
        felica.request_system_code()?
    };

    for system_code in system_codes {
        println!("system=0x{system_code:04X}");
        let (mut system, _) =
            FelicaStandard::polling(reader.driver_mut(), "212F", system_code, 0x00, 0x00)?;

        let mut index = 0u16;
        loop {
            let Some(entry) = system.search_service_code(index)? else {
                break;
            };
            match entry {
                SearchServiceCodeResult::Area {
                    area_code,
                    end_service_code,
                } => {
                    println!("area=0x{area_code:04X} end=0x{end_service_code:04X}");
                }
                SearchServiceCodeResult::Service(code) => {
                    let raw = code.raw();
                    let description = code
                        .attributes_description()
                        .unwrap_or_else(|| "unknown".to_string());
                    println!(
                        "service=0x{raw:04X} attr=0x{:02X} desc={description}",
                        code.attributes()
                    );

                    match system.request_service(&[code]) {
                        Ok(versions) => {
                            let version = versions.first().copied().unwrap_or(0xFFFF);
                            println!("key_version=0x{raw:04X} 0x{version:04X}");
                        }
                        Err(err) => println!("key_version_error=0x{raw:04X} {err}"),
                    }

                    if code.requires_key() {
                        println!("skipped=0x{raw:04X} requires_key");
                    } else {
                        probe_blocks(&mut system, raw);
                    }
                }
            }

            index += 1;
            if index > 4096 {
                break;
            }
        }
    }

    Ok(())
}

fn probe_blocks<D: FelicaDriver + ?Sized>(
    system: &mut FelicaStandard<'_, D>,
    service: u16,
) {
    let mut count = 0u16;
    for block in 0..MAX_PROBE_BLOCKS {
        let elements = [BlockListElement::new(block, 0, 0)];
        match system.read_without_encryption(&[ServiceCode::new(service)], &elements) {
            Ok(blocks) => {
                for data in blocks.iter() {
                    println!("block=0x{service:04X}:{block} {}", hex::encode(data));
                }
                count += 1;
            }
            Err(err) => {
                if block == 0 {
                    println!("read_error=0x{service:04X} block=0 {err}");
                }
                break;
            }
        }
    }
    println!("probe_count=0x{service:04X} {count}");
}


