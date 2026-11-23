# Architecture

Audience: maintainers and AI agents who change the firmware architecture.
This document records design decisions and working proposals. It is not
end-user documentation.

## Decisions and proposals

The project owner has decided:

- PM5 only. The protocols are ABF: ISO14443A, ISO14443B, and FeliCa at
  212 kbps, with ISO 7816-4 short APDUs.
- DEP and NDEF are logical layers. They are not implemented yet.
- The host command selects the protocol. Automatic detection is not
  implemented; the design must leave room for a future scan scheduler.
- The firmware is written in Rust.
- The C firmware in `reference/oldfirmware/` is a read-only reference. It is not
  built or run by the firmware or the tests.
- Tests come before porting: host tests with captured real-card data.
- The first milestone is parity with the C firmware's FeliCa and existing
  host commands. ISO14443A/B and APDU come after parity.

The current implementation also makes these proposals. They are not owner
decisions yet; confirm them before treating them as fixed:

- One `pm5-core` crate for the hardware-independent logic, plus
  `pm5-firmware` for the target shell.
- The module and file split in this document.
- `#![forbid(unsafe_code)]` in `pm5-core` and fixed-size buffers.
- USB may stay in C until the AT32 USB OTG compatibility is known.

## Scope

The firmware targets the PM5 (AT32F435) only. The first milestone is parity
with the C firmware's FeliCa and existing host commands; ISO14443A/B and APDU
come after parity. The eventual protocol set is:

- FeliCa at 212 kbps.
- ISO14443A at 106 kbps.
- ISO14443B at 106 kbps, with ISO 7816-4 short APDUs.

DEP and NDEF are logical layers above these protocols. They are not
implemented yet. ISO15693, LF, iCLASS, and Legic stay out of scope.

Protocol selection is explicit. The host command chooses FeliCa,
ISO14443A, or ISO14443B. There is no automatic protocol detection in the
frame parsers. A future scan scheduler can try the protocols in order with
the field off and the FPGA mode switched between attempts. The per-protocol
sessions already support that; auto-detection must not leak into them.

## Layers

```text
host tools (Go)              pm5ctl, pm5proxy
      |
host protocol (pm5-core)     frame codec, command dispatch
      |
protocol sessions            felica, iso14443a, iso14443b
      |
frame codecs                 per protocol, pure functions
      |
RF transport (pm5-core)      SscBus, Field, Clock
      |
BSP (pm5-firmware)           clock, GPIO, SPI, DMA, TMR, FPGA, USB
```

The RF transport is shared because the SSC byte stream, field control, and
time source are genuinely common. The protocols are not shared. FeliCa,
ISO14443A, and ISO14443B have different framing, sync, CRC, command sets,
and error semantics. Abstracting them into one `NfcFrame` or one
`NfcProtocol` trait would hide exactly the information the firmware needs.

## Crate boundaries

Current proposal. The owner has not ratified the exact crate count.

There are two firmware crates:

- `pm5-core`: `no_std`, `#![forbid(unsafe_code)]`, no hardware access. It
  contains the frame codecs, protocol sessions, host protocol, and RF
  traits. It is tested on the host.
- `pm5-firmware`: the target binary. It implements the RF traits with the
  AT32 peripherals, owns the USB CDC device, and runs the command loop.
  `unsafe` is allowed here only for memory-mapped registers and FFI.

The host tools stay in Go. The RC-S380 diagnostic tool is already Rust.

The core is one crate rather than one crate per protocol because all of it
is compiled for the same MCU with the same target and has no independent
consumer. Splitting it into `pm5-felica`, `pm5-iso14443b`, and so on would
add Cargo plumbing without a boundary that pays for it. If the ISO14443B or
FeliCa logic is later reused by a host tool or another firmware, promote
that module to a crate then. The module boundaries are already the right
shape for that move.

## Module and file boundaries

- `core/src/rf.rs`: hardware traits. One responsibility.
- `core/src/felica/`:
  - `crc.rs`: CRC-16/XMODEM only.
  - `frame.rs`: the FeliCa parser only.
  - `poll.rs`: polling request, response, session policy, diagnostics.
  - `mod.rs`: re-exports and test data.
- `core/src/protocol/`:
  - `command.rs`: command numbers and the response flag.
  - `frame.rs`: host frame encoding, decoding, CRC, streaming resync.
  - `payload.rs`: fixed payload layouts for each command.
  - `dispatch.rs`: routing and the `Handlers` trait.
  - `mod.rs`: re-exports.

Do not add ISO14443A/B or APDU modules before parity. When they are added,
give each protocol its own frame, command, and session files; do not create
empty modules in advance.

The rule for splitting a file is a change in responsibility or a change in
the reason to modify it. Line count alone is not a reason. A module that
contains the parser, polling policy, and diagnostics is too broad; a file
with one type and its `impl` is fine.

## Rules

Current working rules. Treat them as proposals until the owner confirms
them; they are not a substitute for the owner's decisions.

- Abstract the hardware, not the protocols.
- One frame type per protocol. No `NfcFrame` that erases bitrate, coding,
  sync, or CRC.
- Dispatch with typed enums, not `dyn NfcProtocol`, on the MCU.
- Protocol-specific error types. The top layer may wrap them in an enum.
- No global mutable state. A session owns its parser and response state.
- Fixed-size buffers. No allocator in the firmware.
- No panics in parsers. Malformed input resets the parser.
- The host protocol envelope is shared; payloads are per command.
- Command numbers and payload layouts are kept in sync with the Go host.

## Host protocol

The frame envelope is defined in [`protocol.md`](protocol.md). The Rust command enum
lives in `core/src/protocol/command.rs`; the Go command constants live in
`host/internal/protocol/frame.go`. A new command must be added to both.

`GET_INFO` reports capabilities. The flags become true as each protocol is
implemented. `FELICA_POLL` keeps the 38-byte diagnostic response so the
host can show parser state, CRC, raw sample, IDm, and PMm.

## Testing

- `make test` runs `cargo test -p pm5-core` on the host.
- Each module tests its own responsibility.
- Golden data comes from the real card: the Tsukuba student card poll
  response is in `core/src/felica/mod.rs` as test data.
- The FeliCa parser tests cover a byte-aligned stream, bit-shifted streams,
  false syncs, and CRC failures. The stream is bit-reversed relative to the
  decoded frame because the FPGA emits the demodulated bits LSB first.
- The host protocol tests cover chunking, resynchronisation, bad CRCs, and
  dispatch with fake handlers.
- When the BSP is added, test it with a fake `SscBus` on the host and with
  `ssc-test`/`felica-poll` diagnostics on the target.

## Memory layout

The PM5 bootrom occupies `0x08000000-0x08003fff` and jumps to
`0x08004000`. The application links at `0x08004000` with `cortex-m-rt`.
`app/memory.x` reserves the last 32 bytes of RAM for the bootrom and sets
the initial stack pointer to `0x2007ffd8`, matching the C firmware.

The target is `thumbv7em-none-eabi` (soft float), matching the C toolchain
in `reference/oldfirmware/`. The image is a raw `.bin`; `firmware/tools/check_image.py`
checks the stack pointer, the reset vector, and the size before flashing.

## Migration order

1. Port the pure logic to `pm5-core` and test it on the host. Done for
   FeliCa and the host protocol.
2. Build a minimal `cortex-m-rt` image at `0x08004000`. Done.
3. Implement the BSP: clock/PLL, power latch, GPIO, SPI3, SPI4/SSC, DMA,
   TMR2, FPGA load, Gowin JTAG. Keep the core unchanged.
4. Implement USB CDC. Check whether the AT32 USB OTG is DWC2-compatible.
   If it is, `synopsys-usb-otg` + `usb-device` is the first choice. If not,
   keep the C vendor stack behind a byte-pipe FFI or write a `UsbBus`.
5. Wire `pm5_core::protocol::dispatch` to the BSP and reach parity with
   `PING`, `GET_INFO`, `FPGA_INFO`, `FPGA_SSC_TEST`, and `FELICA_POLL`.
6. Remove the C firmware from the build path. Keep `reference/oldfirmware/` as a
   read-only reference until the Rust firmware has been stable on the real
   PM5, then delete it.

## USB decision

Proposal, not a decision.

USB is the only part that may stay in C for a while. The rest of the
firmware does not depend on that choice. The first test is whether the
AT32F435 USB OTG register block matches the Synopsys DWC2 core. The PAC
exposes `usb_otg1_device` and `usb_otg2_device`; reading their register
layout is enough to decide. If the match holds, the Rust stack is the
preferred path. If it does not, the C vendor stack behind a narrow FFI is
better than a rushed USB implementation.
