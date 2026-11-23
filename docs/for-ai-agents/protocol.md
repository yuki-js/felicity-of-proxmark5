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
| `0x0f` | `0x8f` | `REBOOT_BOOTLOADER` | empty | implemented |
| `0x10` | `0x90` | `FELICA_POLL` | request: system code u16 LE; response: status u8, state u8, len u16, crc_ok u8, raw_len u8, raw 16, IDm 8, PMm 8 | reserved |
| `0x20` | `0xA0` | `ISO14443B_REQB` | reserved | reserved |
| `0x30` | `0xB0` | `FPGA_INFO` | response: idcode, usercode, status (3 × u32 LE) | reserved |
| `0x31` | `0xB1` | `FPGA_SSC_TEST` | request: mode u8; response: captured u16, remaining u16, 32 sample bytes | reserved |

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
`version=0x00000100`, and commands `0x01`, `0x02`, `0x0f`. It reports no
protocols yet.

The Go host accepts both formats. If the first payload byte is `{`, it
parses the C reference firmware's JSON:

```json
{"name":"pm5-felica-nfcb","felica":false,"nfcb":false}
```

Otherwise it parses the TLV above. Unknown entry types are skipped using
`len`, so adding capabilities does not break older hosts.

## REBOOT_BOOTLOADER

The firmware sends the response, waits for the USB stack to hand it to the
host, writes the PM5 bootrom common area (`0x2007ffe0`), and resets the MCU.
The USB CDC device re-enumerates as the bootrom (`9ac4:4b8f proxmark3`), so
the current transport is expected to close. The next connection uses the
bootrom's OLD flashing protocol.

A 2-second button hold in the application has the same effect.

## Reserved commands

`FPGA_INFO` will load the embedded PM5 FPGA bitstream on first use, then read
the Gowin IDCODE, USERCODE, and status register over JTAG. The first call can
take about a second. A status of `0xffffffff` means the bitstream did not
load.

`FPGA_SSC_TEST` will configure the FPGA for one of two HF modes and capture
bytes from the SSC/DMA path:

- mode 0: ISO18092/FeliCa reader/listen, 8-bit SSC
- mode 1: HF sniff, 16-bit SSC
- mode 2: ISO18092 envelope probe, 8-bit SSC

A `captured` value greater than zero means the FPGA is clocking the SSC link.
The FPGA mode is turned off before the response is sent.

`FELICA_POLL` will send a 212 kbps FeliCa Polling request with timeslot 0.
The response status is 0 for success, 1 for no or invalid card response, and
2 for a local FPGA/setup error. `state`, `len`, `crc_ok`, and the raw SSC
bytes from the first non-zero byte (where the parser starts looking for the
sync pattern) are diagnostics for the frame parser.

`ISO14443B_REQB` is defined here but not implemented yet.

## Source of truth

The command numbers are shared by `host/internal/protocol/frame.go` and
`firmware/crates/pm5-protocol/src/command.rs`. The TLV layout is in
`firmware/crates/pm5-protocol/src/info.rs` and
`host/internal/device/info.go`. Change both sides together and update the
tests.
