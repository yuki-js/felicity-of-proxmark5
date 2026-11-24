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

# Send one raw FeliCa packet and print the raw response
./target/release/rcs380 raw 0D020123456789abcdef010b00

# Poll, then request the profile key versions for services 000B and 0009
./target/release/rcs380 request-service

# Poll, then read block 0 of profile service 0009
./target/release/rcs380 read
```

`carrier` is useful for checking whether the PM5 sniff path sees the RC-S380
field at all. `poll` emits real 212F/424F poll frames and prints the IDm/PMm
for each card response. `emulate` waits for a PM5 reader to poll it.
`request-service` and `read` use the `felica` crate's high-level command path,
so they poll and activate the card first; they target the PM5 profile service
codes `0x000B` and `0x0009`.

## Raw command

`raw` passes the given bytes to `felica::driver::port100::Device::transceive`
(the public Port-100 initiator exchange). The bytes are one FeliCa packet
starting with the length byte, followed by the command and its data. The
Port-100 adds the `B2 4D` sync and the CRC on transmit, and removes them from
the received packet, so `raw` does not include them. `rx` prints the response
packet in the same form: length byte, response code, and response data.

`raw` sends the packet immediately and does not poll or select a card. It uses
212F and a 1-second exchange timeout. The PM5 target emulator accepts the
addressed commands directly. For a real card, use `poll` to read its IDm and
put that IDm in the raw packet.

### Request Service

Target profile services: `0x000B` is Read Only with Blocks 0-1, and `0x0009`
is Read/Write with Blocks 0-3. The profile IDm is `0123456789abcdef`.

```bash
# Request Service for 0x000B: length 0D, command 02, IDm, Number of Node 01,
# service code 0B 00
./target/release/rcs380 raw 0D020123456789abcdef010b00
```

Expected response packet:

```text
0D 03 01 23 45 67 89 AB CD EF 01 01 00
```

`0D` is the length, `03` is the response code, the next eight bytes are the
IDm, `01` is Number of Node, and `01 00` is the key version `0x0001` in little
endian. An unknown service returns `FF FF` for its key version.

### Read Without Encryption

```bash
# Read Block 0 of service 0x0009: length 0x10, command 06, IDm, Number of
# Service 01, service code 09 00, Number of Block 01, 2-byte Block List
# element 80 00 (Service Code List Order 0, Block Number 0)
./target/release/rcs380 raw 10060123456789abcdef010900018000
```

Expected response packet:

```text
1D 07 01 23 45 67 89 AB CD EF 00 00 01 A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 AA AB AC AD AE AF
```

`1D` is the length, `07` is the response code, the next eight bytes are the
IDm, `00 00` are Status Flag1 and Status Flag2, `01` is Number of Block, and the
last 16 bytes are Block 0. A Block List element with bit 7 set is 2 bytes
(`D0`, `D1`); with bit 7 clear it is 3 bytes (`D0`, `D1`, `D2`) and the Block
Number is little endian in `D1 D2`. Access Mode is `D0` bits 6-4 and must be
`000b`; Service Code List Order is `D0` bits 3-0.

### Request Response

```bash
# Request Response: length 0A, command 04, IDm
./target/release/rcs380 raw 0A040123456789abcdef
```

Expected response packet:

```text
0B 05 01 23 45 67 89 AB CD EF 00
```

The last `00` is Mode0.

## RC-S380 on dejima

The reader is a USB device. When it is attached to the dejima pod, copy the
binary with `scp` and start it over `ssh` as described in
`docs/for-ai-agents/dejima-access.md`. Give the process access to
`/dev/bus/usb`. Do not use `kubectl exec` or `kubectl cp` for the RC-S380.
