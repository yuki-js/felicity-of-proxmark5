//! One-shot raw FeliCa packets over the Port-100 initiator path.

use std::error::Error;
use std::io::{BufRead, Write};

use crate::reader::{open_device, remote_target_212f};

/// Timeout for one raw exchange. It covers the target profile's PMm
/// maximum-response-time bytes.
const RAW_TIMEOUT_MS: u16 = 1000;

/// Sends one FeliCa packet and prints the raw response.
pub(crate) fn raw(args: &[String]) -> Result<(), Box<dyn Error>> {
    if args.is_empty() {
        return Err("raw needs a hex byte string".into());
    }

    let hex_bytes: String = args.concat().split_whitespace().collect();
    let bytes = hex::decode(&hex_bytes)?;
    if bytes.is_empty() {
        return Err("raw needs at least one byte".into());
    }

    let mut device = open_device()?;
    let target = remote_target_212f()?;

    println!("tx: {}", hex::encode(&bytes));
    // Device::transceive is the public Port-100 initiator exchange. It sends
    // the length-prefixed FeliCa packet as-is; the chipset adds the B2 4D sync
    // and CRC, and strips them from the response.
    let response = device.transceive(&target, &bytes, Some(RAW_TIMEOUT_MS))?;
    println!("rx ({} bytes): {}", response.len(), hex::encode(&response));
    Ok(())
}

/// Sends several FeliCa packets over one Port-100 session and prints each
/// raw response.
pub(crate) fn raw_batch(args: &[String]) -> Result<(), Box<dyn Error>> {
    if args.is_empty() {
        return Err("raw-batch needs at least one hex byte string".into());
    }

    let mut packets = Vec::with_capacity(args.len());
    for arg in args {
        let hex_bytes: String = arg.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = hex::decode(&hex_bytes)?;
        if bytes.is_empty() {
            return Err("raw-batch packets must have at least one byte".into());
        }
        packets.push(bytes);
    }

    let mut device = open_device()?;
    let target = remote_target_212f()?;

    for (index, bytes) in packets.iter().enumerate() {
        let number = index + 1;
        println!(
            "[{number}/{}] tx ({} bytes): {}",
            packets.len(),
            bytes.len(),
            hex::encode(bytes)
        );
        let response = device.transceive(&target, bytes, Some(RAW_TIMEOUT_MS))?;
        println!(
            "[{number}/{}] rx ({} bytes): {}",
            packets.len(),
            response.len(),
            hex::encode(&response)
        );
    }
    Ok(())
}

/// Sends hex packets read from stdin, one per line, in a single RF-on
/// session until EOF. Blank lines and lines starting with `#` are skipped.
/// The RF field is switched on once at the start and off again when stdin
/// reaches EOF or a transceive fails, so a passive card keeps its session
/// state across packets sent through this command. Packets are assembled
/// by the caller (for example a Python script) and fed in as hex.
pub(crate) fn session() -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;
    let target = remote_target_212f()?;
    device.chipset().switch_rf(true)?;
    let result = (|| {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let line = line?;
            let hex_bytes: String = line.chars().filter(|c| !c.is_whitespace()).collect();
            if hex_bytes.is_empty() || hex_bytes.starts_with('#') {
                continue;
            }
            let bytes = hex::decode(&hex_bytes)?;
            if bytes.is_empty() {
                continue;
            }
            println!("tx ({} bytes): {}", bytes.len(), hex::encode(&bytes));
            std::io::stdout().flush()?;
            let response = device.transceive(&target, &bytes, Some(RAW_TIMEOUT_MS))?;
            println!(
                "rx ({} bytes): {}",
                response.len(),
                hex::encode(&response)
            );
            std::io::stdout().flush()?;
        }
        Ok(())
    })();
    let _ = device.chipset().switch_rf(false);
    result
}
