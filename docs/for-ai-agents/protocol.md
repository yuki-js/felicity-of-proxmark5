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

| Request | Response | Name | Payload |
| ---: | ---: | --- | --- |
| `0x01` | `0x81` | `PING` | empty |
| `0x02` | `0x82` | `GET_INFO` | response: JSON |
| `0x0f` | `0x8f` | `REBOOT_BOOTLOADER` | empty |
| `0x10` | `0x90` | `FELICA_POLL` | request: system code u16 LE; response: status u8, state u8, len u16, crc_ok u8, raw_len u8, raw 16, IDm 8, PMm 8 |
| `0x20` | `0xA0` | `ISO14443B_REQB` | request: AFI; response: PUPI |
| `0x21` | `0xA1` | `ISO14443A_REQA` | reserved; ISO14443A is not implemented yet |
| `0x30` | `0xB0` | `FPGA_INFO` | response: idcode, usercode, status (3 × u32 LE) |
| `0x31` | `0xB1` | `FPGA_SSC_TEST` | request: mode u8; response: captured u16, remaining u16, 32 sample bytes |

`GET_INFO` returns:

```json
{"name":"pm5-abf","felica":false,"nfca":false,"nfcb":false}
```

The host protocol is implemented in both the Go host and the Rust
`pm5-core` crate. The C reference firmware in `reference/oldfirmware/` implements USB
CDC and the commands up to `FELICA_POLL`; the Rust firmware has the same
codec and dispatch but is still missing the BSP and USB CDC. The in-memory
fake device used by the host tests reports `true` so the host path can be
tested independently.

The command numbers are shared by `host/internal/protocol/frame.go` and
`firmware/core/src/protocol/command.rs`. Change both together.

`REBOOT_BOOTLOADER` sends its response, then the firmware writes the PM5
bootrom common area and resets the MCU. The USB CDC device re-enumerates, so
the current transport is expected to close. The next connection can use the
bootrom's OLD flashing protocol.

`FPGA_INFO` loads the embedded PM5 FPGA bitstream on first use, then reads
the Gowin IDCODE, USERCODE, and status register over JTAG. The first call
can take about a second. A status of `0xffffffff` means the bitstream did
not load.

`FPGA_SSC_TEST` configures the FPGA for one of two HF modes and captures
bytes from the SSC/DMA path:

- mode 0: ISO18092/FeliCa reader/listen, 8-bit SSC
- mode 1: HF sniff, 16-bit SSC
- mode 2: ISO18092 envelope probe, 8-bit SSC

A `captured` value greater than zero means the FPGA is clocking the SSC link.
The FPGA mode is turned off before the response is sent.

`FELICA_POLL` sends a 212 kbps FeliCa Polling request with timeslot 0. The
response status is 0 for success, 1 for no or invalid card response, and 2
for a local FPGA/setup error. `state`, `len`, `crc_ok`, and the raw SSC
bytes from the first non-zero byte (where the parser starts looking for the
sync pattern) are diagnostics for the frame parser. `ISO14443B_REQB` is
defined here but not implemented yet.
