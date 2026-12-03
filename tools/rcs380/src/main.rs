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

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("help");

    match command {
        "info" => diagnostics::info(),
        "carrier" => diagnostics::carrier(parse_seconds(&args, 2, 5)?),
        "poll" => diagnostics::poll(parse_seconds(&args, 2, 10)?),
        "emulate" => emulate::emulate(),
        "poll-target" => emulate::poll_target(),
        "field" => diagnostics::field(parse_seconds(&args, 2, 10)?),
        "raw" => raw::raw(&args[2..]),
        "raw-batch" => raw::raw_batch(&args[2..]),
        "selftest" => selftest::selftest(),
        "request-service" => diagnostics::request_service(),
        "read" => diagnostics::read(),
        "dump" => card::dump(),
        "auth-dump" => auth::dump(args.get(2).map(String::as_str).unwrap_or("data/felica-keys")),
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
        "usage: rcs380 <info|carrier [seconds]|poll [seconds]|emulate|poll-target|field [seconds]|raw <hex bytes>|raw-batch <hex> [<hex> ...]|selftest|request-service|read|dump|auth-dump [keys_dir]>"
    );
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
    eprintln!("  read              poll and read block 0 of profile service 0009");
    eprintln!("  dump              enumerate systems, services, and readable blocks");
    eprintln!("  auth-dump [dir]   authenticate with the JSONL keys and read blocks");
}
