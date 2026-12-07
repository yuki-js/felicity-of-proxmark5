//! RC-S380 diagnostic CLI for PM5 FeliCa tests.
//!
//! This is not part of the PM5 firmware. It drives the Sony RC-S380 through
//! the published `felica` crate.

mod auth;
mod card;
mod diagnostics;
mod emulate;
mod raw;
mod reader;
mod selftest;

use std::env;
use std::error::Error;

use reader::UsbSelector;

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let args: Vec<String> = env::args().skip(1).collect();
    let (selector, args) = parse_global_args(&args)?;
    reader::set_cli_selector(selector);

    let command = args.first().map(String::as_str).unwrap_or("help");

    match command {
        "info" => diagnostics::info(),
        "carrier" => diagnostics::carrier(parse_seconds(&args, 1, 5)?),
        "poll" => diagnostics::poll(parse_seconds(&args, 1, 10)?),
        "emulate" => emulate::emulate(),
        "poll-target" => emulate::poll_target(),
        "field" => diagnostics::field(parse_seconds(&args, 1, 10)?),
        "raw" => raw::raw(&args[1..]),
        "raw-batch" => raw::raw_batch(&args[1..]),
        "selftest" => selftest::selftest(),
        "request-service" => diagnostics::request_service(),
        "read" => {
            eprintln!(
                "warning: 'read' is deprecated; use 'raw'/'raw-batch'/'raw-session' with assembled packets"
            );
            diagnostics::read()
        }
        "dump" => {
            eprintln!(
                "warning: 'dump' is deprecated; use 'raw'/'raw-batch'/'raw-session' with assembled packets"
            );
            card::dump()
        }
        "auth-dump" => {
            eprintln!(
                "warning: 'auth-dump' is deprecated; use 'raw'/'raw-batch'/'raw-session' with assembled packets"
            );
            auth::dump(
                args.get(1)
                    .map(String::as_str)
                    .unwrap_or("data/felica-keys"),
            )
        }
        "raw-session" => raw::session(),
        _ => {
            usage();
            Ok(())
        }
    }
}

fn parse_global_args(
    args: &[String],
) -> Result<(Option<UsbSelector>, Vec<String>), Box<dyn Error>> {
    let mut selector = None;
    let mut remaining = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--usb" {
            i += 1;
            let value = args
                .get(i)
                .ok_or("--usb needs a bus:addr value (for example 001:017)")?;
            selector = Some(UsbSelector::parse(value)?);
        } else if let Some(value) = arg.strip_prefix("--usb=") {
            selector = Some(UsbSelector::parse(value)?);
        } else {
            remaining.push(arg.clone());
        }
        i += 1;
    }
    Ok((selector, remaining))
}

fn parse_seconds(args: &[String], index: usize, default: u64) -> Result<u64, Box<dyn Error>> {
    match args.get(index) {
        Some(value) => Ok(value.parse()?),
        None => Ok(default),
    }
}

fn usage() {
    eprintln!(
        "usage: rcs380 [--usb <bus:addr>] <info|carrier [seconds]|poll [seconds]|emulate|poll-target|field [seconds]|raw <hex bytes>|raw-batch <hex> [<hex> ...]|raw-session|selftest|request-service|read|dump|auth-dump [keys_dir]>"
    );
    eprintln!();
    eprintln!("  --usb <bus:addr>  select RC-S380 by USB bus/device (example: 001:017)");
    eprintln!("                    fallback: RCS380_USB env var, then first RC-S380");
    eprintln!();
    eprintln!("  info              show the attached reader");
    eprintln!("  carrier [secs]    turn the RF carrier on for N seconds (default 5)");
    eprintln!("  poll [secs]       poll FeliCa cards for N seconds (default 10)");
    eprintln!("  emulate           emulate a FeliCa Standard card for poll and command sequences");
    eprintln!("  poll-target       answer repeated polls only, until interrupted");
    eprintln!(
        "  field [secs]      listen as a target and report whether the initiator field is on"
    );
    eprintln!("  raw <hex bytes>   send one raw FeliCa packet and print the raw response");
    eprintln!("  raw-batch <hex>.. send several raw packets over one Port-100 session");
    eprintln!("  selftest          check the PM5 FeliCa target profile in one session");
    eprintln!("  request-service   poll and request key versions for profile services 000B/0009");
    eprintln!(
        "  read              poll and read block 0 of profile service 0009 (deprecated; use raw/raw-session with assembled packets)"
    );
    eprintln!(
        "  dump              enumerate systems, services, and readable blocks (deprecated; use raw/raw-session with assembled packets)"
    );
    eprintln!(
        "  auth-dump [dir]   authenticate with the JSONL keys and read blocks (deprecated; use raw-session with assembled packets)"
    );
    eprintln!("  raw-session       send hex packets from stdin in one RF-on session until EOF");
}
