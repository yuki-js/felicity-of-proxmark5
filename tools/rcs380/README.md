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

# Show a specific RC-S380 when two are connected
./target/release/rcs380 --usb 001:017 info

# Turn the RF carrier on for 5 seconds
./target/release/rcs380 carrier 5

# Poll FeliCa cards for 10 seconds
./target/release/rcs380 poll 10

# Emulate a FeliCa Standard card for poll and command sequences
./target/release/rcs380 emulate

# Answer repeated polls only, until interrupted
./target/release/rcs380 poll-target

# Listen as a target and report whether the initiator field is on
./target/release/rcs380 field 10

# Send one raw FeliCa packet and print the raw response
./target/release/rcs380 raw 0600ffff0000

# Send several raw packets over one Port-100 session
./target/release/rcs380 raw-batch 0600ffff0000 0d0201130300e2232603018b1a

# Check the PM5 FeliCa target profile in one session
./target/release/rcs380 selftest

# Poll and request key versions for profile services 000B and 0009
./target/release/rcs380 request-service

# Poll and read block 0 of profile service 0009
./target/release/rcs380 read

# Enumerate systems, services, and readable blocks
./target/release/rcs380 dump

# Authenticate with JSONL keys and read keyed blocks
./target/release/rcs380 auth-dump data/felica-keys
```

`--usb <bus:addr>` selects the RC-S380 by USB bus and device address. If
`--usb` is not given, `RCS380_USB` is used when it is set. If neither is set,
`rcs380` opens the first RC-S380 it finds.

## RC-S380 on dejima

The reader is a USB device. When it is attached to the dejima pod, use
`host/scripts/prepare.sh` to build and copy `rcs380`, then use
`host/scripts/dssh.sh` for the commands that
`docs/for-ai-agents/dejima-access.md` allows. Do not call `ssh`, `scp`,
`kubectl exec`, or `kubectl cp` directly.

Terminal 1 on devpod keeps the PM5 target mode running while terminal 2 runs
the selftest:

```bash
# Terminal 1, devpod
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 felica-emulate 5
```

```bash
# Terminal 2, devpod
./host/scripts/dssh.sh '/tmp/rcs380 selftest'
```

For a poll-only PM5 (`felica-poll`), start `poll-target` and read its log
through `dssh.sh`. `emulate` is for a reader that sends command sequences after
Polling.

```bash
./host/scripts/dssh.sh 'chmod +x /tmp/rcs380; nohup /tmp/rcs380 poll-target >/tmp/rcs380.log 2>&1 < /dev/null &'
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
./host/scripts/dssh.sh 'tail -20 /tmp/rcs380.log'
./host/scripts/dssh.sh 'pkill -f /tmp/rcs380'
```

When two RC-S380 readers are connected, select the target reader explicitly:

```bash
./host/scripts/dssh.sh 'lsusb | grep -i 054c'
./host/scripts/dssh.sh '/tmp/rcs380 --usb 001:012 poll 5'
./host/scripts/dssh.sh '/tmp/rcs380 --usb 001:017 poll 5'
```
