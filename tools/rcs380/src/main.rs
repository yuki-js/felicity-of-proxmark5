//! RC-S380 diagnostic CLI for PM5 FeliCa tests.
//!
//! This is not part of the PM5 firmware. It drives the Sony RC-S380 through
//! the published `felica` crate.

use std::env;
use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use felica::felica_standard::{
    BlockListElement, EmulatedArea, EmulatedService, EmulatedSystem, FelicaStandard,
    FelicaStandardEmulator,
};
use felica::{LocalTarget, ReaderPreference, RemoteTarget, ServiceCode, open_port100, open_reader};

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("help");

    match command {
        "info" => info(),
        "carrier" => carrier(parse_seconds(&args, 2, 5)?),
        "poll" => poll(parse_seconds(&args, 2, 10)?),
        "emulate" => emulate(),
        "field" => field(parse_seconds(&args, 2, 10)?),
        "raw" => raw(&args[2..]),
        "request-service" => request_service(),
        "read" => read(),
        _ => {
            usage();
            Ok(())
        }
    }
}

fn parse_seconds(args: &[String], index: usize, default: u64) -> Result<u64, Box<dyn Error>> {
    match args.get(index) {
        Some(value) => Ok(value.parse()?),
        None => Ok(default),
    }
}

fn usage() {
    eprintln!(
        "usage: rcs380 <info|carrier [seconds]|poll [seconds]|emulate|field [seconds]|raw <hex bytes>|request-service|read>"
    );
    eprintln!();
    eprintln!("  info              show the attached reader");
    eprintln!("  carrier [secs]    turn the RF carrier on for N seconds (default 5)");
    eprintln!("  poll [secs]       poll FeliCa cards for N seconds (default 10)");
    eprintln!("  emulate           emulate a FeliCa Standard card until interrupted");
    eprintln!(
        "  field [secs]      listen as a target and report whether the initiator field is on"
    );
    eprintln!("  raw <hex bytes>   send one raw FeliCa packet and print the raw response");
    eprintln!("  request-service   poll and request key versions for profile services 000B/0009");
    eprintln!("  read              poll and read block 0 of profile service 0009");
}

fn info() -> Result<(), Box<dyn Error>> {
    let reader = open_reader(ReaderPreference::ForcePort100)?;
    println!(
        "reader: {} - {} ({})",
        reader.vendor_name().unwrap_or("unknown"),
        reader.product_name().unwrap_or("unknown"),
        reader.chipset_name()
    );
    Ok(())
}

fn carrier(seconds: u64) -> Result<(), Box<dyn Error>> {
    let mut device = open_port100()?;
    device.chipset().switch_rf(true)?;
    println!("carrier on for {seconds}s");
    thread::sleep(Duration::from_secs(seconds));
    device.mute()?;
    println!("carrier off");
    Ok(())
}

fn field(seconds: u64) -> Result<(), Box<dyn Error>> {
    let mut device = open_port100()?;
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

fn raw(args: &[String]) -> Result<(), Box<dyn Error>> {
    if args.is_empty() {
        return Err("raw needs a hex byte string".into());
    }

    let hex_bytes: String = args.concat().split_whitespace().collect();
    let bytes = hex::decode(&hex_bytes)?;
    if bytes.is_empty() {
        return Err("raw needs at least one byte".into());
    }

    let mut device = open_port100()?;
    let target = RemoteTarget::new("212F")?;

    println!("tx: {}", hex::encode(&bytes));
    // Device::transceive is the public Port-100 initiator exchange. It sends
    // the length-prefixed FeliCa packet as-is; the chipset adds the B2 4D sync
    // and CRC, and strips them from the response. The 1 s timeout covers the
    // profile's PMm maximum-response-time bytes.
    let response = device.transceive(&target, &bytes, Some(1000))?;
    println!("rx ({} bytes): {}", response.len(), hex::encode(&response));
    Ok(())
}

fn request_service() -> Result<(), Box<dyn Error>> {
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

fn read() -> Result<(), Box<dyn Error>> {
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

fn poll(seconds: u64) -> Result<(), Box<dyn Error>> {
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

fn emulate() -> Result<(), Box<dyn Error>> {
    let mut device = open_port100()?;

    let idm: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF];
    let pmm: [u8; 8] = [0x00, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];

    let mut system = EmulatedSystem::new(0x0123, idm, pmm)?;
    system.add_service(EmulatedService::new(ServiceCode::new(0x0048), 12))?;

    let mut area = EmulatedArea::new(0x1000, 0x1FFF)?;
    area.add_service(EmulatedService::new(ServiceCode::new(0x1009), 8))?;
    system.add_area(area)?;

    let mut emulator = FelicaStandardEmulator::new();
    emulator.add_system(system);

    let target = LocalTarget::new("212F")?;
    eprintln!("emulating FeliCa Standard system 0x0123; waiting for an initiator");

    let mut waits = 0u32;
    loop {
        let local = match device.listen_type_f(&target, 1.0, |request| {
            eprintln!(
                "polling request: system=0x{:04X} request=0x{:02X} raw={}",
                request.system_code,
                request.request_code,
                hex::encode(&request.raw)
            );
            emulator.polling_response(request.system_code, request.request_code)
        })? {
            Some(local) => {
                waits = 0;
                local
            }
            None => {
                waits += 1;
                if waits % 5 == 0 {
                    eprintln!("still waiting for an initiator ({waits} s)");
                }
                continue;
            }
        };

        let Some(first_frame) = local.data.tt3_cmd else {
            eprintln!("initiator detected without a first frame");
            continue;
        };

        eprintln!("first frame: {}", hex::encode(&first_frame));
        let mut next_frame = Some(first_frame);
        while let Some(frame) = next_frame {
            let response = match emulator.handle_frame(&frame) {
                Some(response) => response,
                None => {
                    eprintln!("no response for command, ending session");
                    break;
                }
            };
            eprintln!("response: {}", hex::encode(&response));
            next_frame = device.send_response_receive_command(&response, 1000)?;
            if let Some(next) = next_frame.as_ref() {
                eprintln!("next frame: {}", hex::encode(next));
            }
        }

        emulator.power_off();
    }
}
