# felicity-of-proxmark5

PM5-only ABF reader: FeliCa, ISO14443A, and ISO14443B. Proxmark5 最高の瞬間.

## Scope

- Proxmark5 (AT32F435) only.
- FeliCa at 212 kbps.
- ISO14443A and ISO14443B at 106 kbps.
- ISO 7816-4 short APDUs for ISO14443B cards.
- DEP and NDEF are logical layers; they are not implemented yet.
- No Proxmark3 compatibility, LF, iCLASS, Legic, ISO15693, BWM, or CEP.

## Layout

```text
firmware/                  Rust firmware (pm5-core and pm5-firmware)
reference/oldfirmware/    C reference firmware (read-only)
host/                      Go host CLI, proxy, and protocol tests
docs/for-ai-agents/        design, protocol, and lab notes for AI agents
  architecture.md          layer, crate, and module boundaries
  protocol.md              host <-> PM5 frame format
  rc-s380.md               RC-S380 diagnostic notes
  dejima-access.md         dejima procedure
reference/upstream-proxmark3  pinned upstream source for reference
reference/felica-rs        pinned RC-S380 / FeliCa Rust reference
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The Rust side now has the hardware-independent core:

- FeliCa parser, CRC-16/XMODEM, polling session, and false-sync/CRC recovery
  policy.
- Host protocol frame codec, command dispatch, and payload layouts.

The first milestone is parity with the C firmware: USB CDC, `PING`,
`GET_INFO`, `FPGA_INFO`, the SSC test, and `FELICA_POLL`. The Rust binary
currently builds a minimal `cortex-m-rt` image at `0x08004000`; the BSP, USB
CDC, and FPGA loader are the next steps.

The C firmware in `reference/oldfirmware/` is a read-only reference. The PM5 currently
runs the C image; the Rust tests do not build or run it. Do not rebuild it.

## Build and test

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping

cd ../firmware
make test
make build
```

`make build` produces `firmware/build/smoke.bin`. The Rust image does not
implement USB yet; it contains only the vector table and a `wfi` loop. It is a
link smoke test, not a flashable firmware. Do not flash it over the working C
image.

Once a firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
```
