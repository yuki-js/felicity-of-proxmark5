//! Reader information, RF diagnostics, and high-level profile commands.

use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use felica::felica_standard::{BlockListElement, FelicaStandard};
use felica::{ReaderPreference, ServiceCode, open_reader};

use crate::reader::open_device;

/// Shows the attached reader.
pub(crate) fn info() -> Result<(), Box<dyn Error>> {
    let reader = open_reader(ReaderPreference::ForcePort100)?;
    println!(
        "reader: {} - {} ({})",
        reader.vendor_name().unwrap_or("unknown"),
        reader.product_name().unwrap_or("unknown"),
        reader.chipset_name()
    );
    Ok(())
}

/// Turns the RF carrier on for `seconds`.
pub(crate) fn carrier(seconds: u64) -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;
    device.chipset().switch_rf(true)?;
    println!("carrier on for {seconds}s");
    thread::sleep(Duration::from_secs(seconds));
    device.mute()?;
    println!("carrier off");
    Ok(())
}

/// Listens as a target and reports the initiator field state.
pub(crate) fn field(seconds: u64) -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;
    device.chipset().set_target_rf("212F")?;
    device.chipset().apply_target_defaults()?;
    // Ask the chipset to report when the initiator field is off. Without
    // this, an absent field and an absent frame both look like a timeout.
    device.chipset().configure_target(&[("rf_off_error", 1)])?;

    println!("listening for an initiator field for {seconds}s");
    let start = Instant::now();
    let mut last = String::new();

    while start.elapsed() < Duration::from_secs(seconds) {
        let state = match device.chipset().target_exchange_rf(
            0,
            0xFFFF,
            false,
            &[],
            &[],
            false,
            false,
            500,
            None,
        ) {
            Ok(data) => format!("frame {}", hex::encode(data)),
            Err(err) => format!("{err}"),
        };
        if state != last {
            println!("{state}");
            last = state;
        }
        thread::sleep(Duration::from_millis(5));
    }

    Ok(())
}

/// Polls FeliCa cards for `seconds`.
pub(crate) fn poll(seconds: u64) -> Result<(), Box<dyn Error>> {
    let mut reader = open_reader(ReaderPreference::ForcePort100)?;
    let start = Instant::now();
    let mut ok = 0u32;
    let mut fail = 0u32;

    while start.elapsed() < Duration::from_secs(seconds) {
        match FelicaStandard::polling_multi(
            reader.driver_mut(),
            &["212F", "424F"],
            0xFFFF,
            0x00,
            0x00,
        ) {
            Ok((_, result)) => {
                ok += 1;
                println!(
                    "OK  idm={} pmm={}",
                    hex::encode(&result.idm),
                    hex::encode(&result.pmm)
                );
            }
            Err(err) => {
                fail += 1;
                println!("ERR {err}");
            }
        }
    }

    println!("poll done: ok={ok} fail={fail}");
    Ok(())
}

/// Polls, then requests the profile key versions for services 000B and 0009.
pub(crate) fn request_service() -> Result<(), Box<dyn Error>> {
    let mut reader = open_reader(ReaderPreference::ForcePort100)?;
    let (mut felica, polled) =
        FelicaStandard::polling(reader.driver_mut(), "212F", 0xFFFF, 0x00, 0x00)?;
    println!(
        "idm={} pmm={}",
        hex::encode(&polled.idm),
        hex::encode(&polled.pmm)
    );

    let versions = felica.request_service(&[ServiceCode::new(0x000B), ServiceCode::new(0x0009)])?;
    println!("0x000B key version: 0x{:04X}", versions[0]);
    println!("0x0009 key version: 0x{:04X}", versions[1]);
    Ok(())
}

/// Polls, then reads block 0 of profile service 0009.
pub(crate) fn read() -> Result<(), Box<dyn Error>> {
    let mut reader = open_reader(ReaderPreference::ForcePort100)?;
    let (mut felica, _) = FelicaStandard::polling(reader.driver_mut(), "212F", 0xFFFF, 0x00, 0x00)?;

    let blocks = felica.read_without_encryption(
        &[ServiceCode::new(0x0009)],
        &[BlockListElement::new(0, 0, 0)],
    )?;
    for (index, block) in blocks.iter().enumerate() {
        println!("block {index}: {}", hex::encode(block));
    }
    Ok(())
}
