# rcs380

Diagnostic CLI for the Sony RC-S380 (PaSoRi) used with the PM5. It imports
the published `felica` crate from crates.io and is independent of the PM5
firmware.

## Build

```bash
cd tools/rcs380
cargo build --release
```

If `CARGO_HOME` points at a read-only directory, set a writable one:

```bash
CARGO_HOME=/tmp/opencode/cargo-home cargo build --release
```

The binary is `target/release/rcs380`. The RC-S380 needs USB access for the
user or container that runs it.

## Commands

```bash
# Show the attached reader
./target/release/rcs380 info

# Turn the RF carrier on for 5 seconds
./target/release/rcs380 carrier 5

# Poll FeliCa cards for 10 seconds
./target/release/rcs380 poll 10

# Emulate a FeliCa Standard card until interrupted
./target/release/rcs380 emulate
```

`carrier` is useful for checking whether the PM5 sniff path sees the RC-S380
field at all. `poll` emits real 212F/424F poll frames and prints the IDm/PMm
for each card response. `emulate` waits for a PM5 reader to poll it.

## RC-S380 on dejima

The reader is a USB device. When it is attached to the dejima pod, run the
binary there and give the process access to `/dev/bus/usb`. The pod's
`kubectl exec` runs as root, which is sufficient for a diagnostic session.
