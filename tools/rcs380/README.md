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

# Answer repeated FeliCa polls only, until interrupted
./target/release/rcs380 poll-target

# Send one raw FeliCa packet and print the raw response
./target/release/rcs380 raw 0D020123456789abcdef010b00

# Send several raw packets over one Port-100 session
./target/release/rcs380 raw-batch 0D020123456789abcdef010b00 0A040123456789abcdef

# Check the PM5 FeliCa target profile in one Port-100 session
./target/release/rcs380 selftest

# Poll, then request the profile key versions for services 000B and 0009
./target/release/rcs380 request-service

# Poll, then read block 0 of profile service 0009
./target/release/rcs380 read
```

`carrier` is useful for checking whether the PM5 sniff path sees the RC-S380
field at all. `poll` emits real 212F/424F poll frames and prints the IDm/PMm
for each card response. `emulate` waits for a PM5 reader to poll it and then
serves Request Service and Read command sequences. `poll-target` emulates the
same IDm/PMm but uses a 50 ms window and returns to listening after each
polling response, so it spends most of its time listening instead of waiting
for a follow-up; use it for `pm5ctl felica-poll`. Use `emulate` for command
sequences. `request-service` and `read` use the
`felica` crate's high-level command path, so they poll and activate the card
first; they target the PM5 profile service codes `0x000B` and `0x0009`.

## Polling-only target

`poll-target` calls `listen_type_f` with a 50 ms window, answers SENSF_REQ with
IDm `0123456789abcdef` and PMm `0001ffffffffffff`, and immediately returns to
the listen loop. It never calls `send_response_receive_command`, so a follow-up
command is ignored and listening resumes. `emulate` keeps a 1-second window
because it must stay on the link for Request Service and Read; that wait is why
a poll-only reader was answered only 8/20 to 11/20 times. Use `poll-target` for
`pm5ctl felica-poll` and `emulate` for readers that poll and then send commands.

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

`raw-batch <hex> [<hex> ...]` opens the Port-100 once and sends each argument
as one packet in order, printing the request and response for each. Each
argument is one complete length-prefixed packet without the `B2 4D` sync and
CRC, as in `raw`.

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

## Selftest

`selftest` opens the Port-100 once and sends these packets in order:

```text
0D020123456789abcdef010b00          Request Service for service 0x000B
0A040123456789abcdef                Request Response
10060123456789abcdef010900018000    Read Without Encryption, block 0 of 0x0009
```

For each packet it prints one compact line with the request, the raw response,
and the decoded fields. It then prints `PASS: 3/3 packets matched the PM5
FeliCa target profile` or `FAIL: n/3 packets mismatched` and exits nonzero on
a failure.

The validator rejects a response that is missing, has the wrong total length,
a length byte that does not match the total, the wrong response code, or a
foreign IDm. It also rejects a wrong Request Service node count or key version,
a Request Response mode other than `0x00`, and a Read Without Encryption status
flag, block count, or block data other than `00`, `00`, `01`, and `a0`..`af`.

`selftest` only sends initiator packets. It does not put the PM5 into target
mode, so run `pm5ctl felica-emulate` on the PM5 at the same time.

Expected field values:

```text
Request Service:          code=0x03 idm=0123456789abcdef nodes=1 key_version=0x0001
Request Response:         code=0x05 idm=0123456789abcdef mode=0x00
Read Without Encryption:  code=0x07 idm=0123456789abcdef status=00/00 blocks=1 data=a0a1a2a3a4a5a6a7a8a9aaabacadaeaf
```

## RC-S380 on dejima

The reader is a USB device. When it is attached to the dejima pod, copy the
binary with `scp` and start it over `ssh` as described in
`docs/for-ai-agents/dejima-access.md`. Give the process access to
`/dev/bus/usb`. Do not use `kubectl exec` or `kubectl cp` for the RC-S380.

Exact deployment and selftest commands:

```bash
cd tools/rcs380
cargo build --release
cp target/release/rcs380 /tmp/opencode/rcs380
scp -P 22 /tmp/opencode/rcs380 \
  user@dejima.aok.svc.cluster.local:/tmp/rcs380
```

Terminal 1 on devpod keeps the PM5 target mode running while terminal 2 runs
the selftest over SSH:

```bash
# Terminal 1, devpod
pm5ctl -port tcp://127.0.0.1:4000 felica-emulate 5
```

```bash
# Terminal 2, devpod
ssh -p 22 user@dejima.aok.svc.cluster.local \
  'chmod +x /tmp/rcs380; /tmp/rcs380 selftest'
```

For a poll-only PM5 (`felica-poll`), run `poll-target` in the background and
read its log. `emulate` is for a reader that sends command sequences after
Polling.

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local \
  'chmod +x /tmp/rcs380; nohup /tmp/rcs380 poll-target >/tmp/rcs380.log 2>&1 < /dev/null &'
pm5ctl -port tcp://127.0.0.1:4000 felica-poll
ssh -p 22 user@dejima.aok.svc.cluster.local 'tail -20 /tmp/rcs380.log'
ssh -p 22 user@dejima.aok.svc.cluster.local 'pkill -f /tmp/rcs380'
```
