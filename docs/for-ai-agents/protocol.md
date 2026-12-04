# Host <-> PM5 protocol

Audience: implementers of the Go host and the Rust firmware, and anyone
adding or debugging a command. This is a wire contract, not end-user
documentation.

This is the minimal protocol used by `host/` and the PM5-only firmware. It
deliberately does not reuse the PM3 NG command set.

## Frame

All multi-byte fields are little endian.

| Offset | Size | Field |
| ---: | ---: | --- |
| 0 | 2 | magic `0xA5 0x5A` |
| 2 | 1 | version (`0x01`) |
| 3 | 1 | command |
| 4 | 1 | sequence |
| 5 | 2 | payload length |
| 7 | N | payload |
| 7+N | 2 | CRC-16/CCITT-FALSE over the header and payload |

The maximum payload is 4096 bytes. The CRC is CRC-16/CCITT-FALSE:
polynomial `0x1021`, initial value `0xFFFF`, no final XOR.

## Commands

The high bit of the command byte marks a response. A request `0x01` is
answered with `0x81`.

| Request | Response | Name | Payload | Status |
| ---: | ---: | --- | --- | --- |
| `0x01` | `0x81` | `PING` | empty | implemented |
| `0x02` | `0x82` | `GET_INFO` | response: TLV | implemented |
| `0x03` | `0x83` | `POWER_OFF` | empty | implemented |
| `0x0f` | `0x8f` | `REBOOT_BOOTLOADER` | empty | implemented |
| `0x10` | `0x90` | `FELICA_POLL` | request: system code u16 LE; response: status u8, state u8, len u16, crc_ok u8, raw_len u8, raw 16, IDm 8, PMm 8 | implemented |
| `0x11` | `0x91` | `FELICA_READ` | request: system code u16 LE, service code u16 LE, block count u8, block numbers u8[count]; response: status u8, status_flag1 u8, status_flag2 u8, block count u8, then block_count*16 bytes | implemented |
| `0x20` | `0xA0` | `ISO14443B_REQB` | reserved | reserved |
| `0x30` | `0xB0` | `FPGA_INFO` | response: idcode, usercode, status (3 × u32 LE) | implemented |
| `0x31` | `0xB1` | `FPGA_SSC_TEST` | request: mode u8; response: captured u16, remaining u16, 32 sample bytes | implemented |

## GET_INFO

The Rust firmware returns TLV:

```text
u8   format_version = 1
u8   name_len
u8   name[name_len]
u8   entry_count
entry:
     u8 type
     u8 len
     u8 value[len]
```

Entry types:

| Type | Value | Meaning |
| ---: | --- | --- |
| `0x01` | bytes | build identifier (`rust`) |
| `0x02` | u32 LE | firmware version (`0x00000100` for 0.1.0) |
| `0x10` | u8 | protocol id: 1 = FeliCa, 3 = ISO14443B |
| `0x20` | u8 | command id implemented by this firmware |

The current firmware reports `name=felicity-pm5`, `build=rust`,
`version=0x00000100`, protocol `0x01` (FeliCa), and commands `0x01`, `0x02`,
`0x03`, `0x0f`, `0x10`, `0x11`, `0x30`, `0x31`, `0x32`, `0x33`, `0x41`, `0x42`.

The Go host accepts both formats. If the first payload byte is `{`, it
parses the C reference firmware's JSON:

```json
{"name":"pm5-felica-nfcb","felica":false,"nfcb":false}
```

Otherwise it parses the TLV above. Unknown entry types are skipped using
`len`, so adding capabilities does not break older hosts.

## POWER_OFF

The firmware sends the response, waits 100 ms for the USB stack to hand it to
the host, then drives the PM5 power latch (`PB0`) low and waits for the power
to drop. The device disappears from USB.

The button path is local: holding the button for at least one second starts
the four-LED blink, and releasing it after the 100 ms release check powers
off. Pressing it again during the release check cancels the power-off. The
application does not use a button hold for the bootrom.

On the tested PM5, the USB command dropped the device from the bus even with
USB connected. If a different power path keeps the board alive, unplug USB.
The button power-off is the original PM5 behavior.

## REBOOT_BOOTLOADER

The firmware sends the response, waits for the USB stack to hand it to the
host, writes the PM5 bootrom common area (`0x2007ffe0`), and resets the MCU.
The USB CDC device re-enumerates as the bootrom (`9ac4:4b8f proxmark3`), so
the current transport is expected to close. The next connection uses the
bootrom's OLD flashing protocol.

The bootrom is also entered by holding the button during power-up, or by the
3-second boot window and the USB-error loop before the application starts.

## FPGA and FeliCa commands

`FPGA_INFO` loads the embedded PM5 FPGA bitstream on first use, then reads
the Gowin IDCODE, USERCODE, and status register over JTAG. The first call can
take about a second. A status of `0xffffffff` means the bitstream did not
load. The verified PM5 reports `idcode=0x1100381b`, `usercode=0x00004e9b`,
and `status=0x0001f020`.

`FPGA_SSC_TEST` configures the FPGA for one of these modes and captures bytes
from the SSC/DMA path:

- mode 0: HF reader/listen without a poll, 8-bit SSC
- mode 1: HF sniff, 16-bit SSC
- mode 2: ISO18092 envelope probe, 8-bit SSC
- mode 3: ISO18092 target listen, 8-bit SSC. No reader field; the FPGA
  demodulates an external reader's field.

A `captured` value greater than zero means the FPGA is clocking the SSC link.
The FPGA mode is turned off before the response is sent.

`FELICA_POLL` is an application-level transaction. The application builds
the 212 kbps polling request, including the preamble, system code, timeslot,
and CRC. The system's generic ISO18092 transport turns the field on, moves
the bytes through the SSC, captures a 16 KB raw window, and turns the field
off. The 16 KB window keeps the field on for about 1.8 s, so a card emulator
can answer through its USB round trip. The Rust `pm5-felica` parser skips
leading zeros, finds the sync at a bit offset in either polarity, checks the
length and CRC, and returns IDm and PMm. The response status is 0 for success, 1 for no or invalid card
response, 2 for a local FPGA/setup error, and 3 when the card emulator is
active and the command is rejected to avoid interrupting it. `state`, `len`,
`crc_ok`, and the first raw SSC bytes from the first non-zero sample are
diagnostics.

`FELICA_READ` polls a card with the given system code, then sends a Read
Without Encryption command (U-MAN 4.4.5) for one service code and an explicit
block list. The request payload is `system_code` u16 LE, `service_code` u16
LE, `block_count` u8, and `block_count` block numbers as u8 values. The
response payload is `status` u8, `status_flag1` u8, `status_flag2` u8,
`block_count` u8, then `block_count * 16` bytes of block data. `status` uses
the same 0/1/2/3 convention as `FELICA_POLL`; `status_flag1` and `status_flag2`
are the FeliCa Status Flags from the card response.

On the PM5, `FPGA_INFO` and all SSC modes run. `FELICA_POLL` returned the
Tsukuba card response 10 times out of 10:

```text
status=0 state=5 len=22 crc=true
idm=01 13 03 00 e2 23 26 03
pmm=03 32 42 82 82 47 aa ff
```

With the RC-S380 FeliCa Standard emulator, one poll in 20 returned the
emulated card:

```text
status=0 state=5 len=22 crc=true
idm=01 23 45 67 89 ab cd ef
pmm=00 01 ff ff ff ff ff ff
```

The RC-S380 log showed the PM5 polling request and the emulated response.
The hit rate is still low because the PM5 to RC-S380 RF margin is small.

`FELICA_EMULATE` (0x32) listens as an ISO18092 target. The request payload is
`seconds` (1-5) followed by an optional signed slot-0 offset in SSC ticks
(i16 LE). The response payload is `requests` u16 LE and `responses` u16 LE.
The application answers polling requests with IDm
`0123456789abcdef`, PMm `0001ffffffffffff`, and test System code 0x0123 in
slot 0. The offset is a calibration knob; 0 is the nominal slot-0 start.
Polling accepts `0xFF` wildcard bytes; a Request Code 0x01 response returns
0x0123. The target also answers Request Service (`0x02`/`0x03`), Request
Response (`0x04`/`0x05`), and Read Without Encryption (`0x06`/`0x07`) for
profile services 0x000B and 0x0009.

With the PM5 in the orientation that couples with the RC-S380 reader, a 2
second polling-only run returned 138 requests and 138 responses; the RC-S380
accepted all 138. The 2026-11-24 target run counted 344 requests and 344
responses with the RC-S380 reader. The frame, CRC, and slot-0 timing were
correct. Earlier failures were the antenna orientation.

`FPGA_SET_PWM` (0x33) sets the PM5 BOOST PWM low-count. The request payload
is a 12-bit duty (u16 LE); the response is one success byte. The firmware
default is 0x400. The FPGA default 0x800 was too weak for a passive card on
the bench board: 0x800 gave 0/10 and 0x400 gave 20/20 with the student card.
The setting persists until reset and is meant for calibration.

The live 32-byte SSC window was captured with the pre-refactor `ssc-test
poll` mode and remains a regression test in `pm5-felica`.

`ISO14443B_REQB` is defined here but not implemented yet.

## Source of truth

The command numbers are shared by `host/internal/protocol/frame.go` and
`firmware/application/pm5-protocol/src/command.rs`. The TLV layout is in
`firmware/application/pm5-protocol/src/info.rs` and
`host/internal/device/info.go`. The fixed payloads are in
`firmware/application/pm5-protocol/src/payload.rs`. The FeliCa parser is in
`firmware/application/pm5-felica/src/parser.rs`, and the target profile is in
`firmware/application/pm5-felica/src/target/`. Change both sides together and
update the tests.
