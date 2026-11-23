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
firmware/                  Rust firmware workspace
  crates/at32-spl-sys/     AT32 SPL and the board C shim
  crates/at32-usb-sys/     AT32 USB device library and the CDC shim
  crates/pm5-hal/          hardware traits
  crates/pm5-protocol/     host frame codec, TLV info, dispatch
  crates/pm5-system/       entry, boot, board, USB, Services
  crates/pm5-app/          final binary and the protocol loop
host/                      Go host CLI, proxy, and protocol tests
reference/oldfirmware/     C reference firmware (read-only)
docs/for-ai-agents/        design, protocol, and lab notes for AI agents
  architecture.md          layer, crate, and module boundaries
  protocol.md              host <-> PM5 frame and TLV layout
  dejima-access.md         dejima procedure
reference/upstream-proxmark3  pinned upstream source for reference
reference/felica-rs        pinned RC-S380 / FeliCa Rust reference
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The Rust firmware now:

- Enumerates as `9ac4:4b8f PM5 Felicity` over USB CDC.
- Answers `PING`, TLV `GET_INFO`, and `REBOOT_BOOTLOADER`.
- Returns to the PM5 bootrom on `REBOOT_BOOTLOADER` or a 2-second button hold.
- Keeps the boot sequence in `pm5-system`; the application only sees
  `Services` (USB bytes, all four LEDs, the button, time, and reboot).
- Is flashed and verified on the PM5, including a bootrom round trip and
  reflashing.

`GET_INFO` uses a versioned TLV payload. The Go host also accepts the C
reference firmware's JSON, so the same `pm5ctl` works with both images.

The C firmware in `reference/oldfirmware/` is a read-only reference. The Rust
tests do not build or run it. Do not rebuild it.

## Build and test

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping

cd ../firmware
make test
make build
```

`make build` produces `firmware/build/felicity-pm5.bin`, linked at
`0x08004000`.

Once a firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
```

## Next

1. `FPGA_INFO` and `FPGA_SSC_TEST` over the FPGA JTAG/SSC path.
2. `FELICA_POLL` and the FeliCa frame parser.
3. ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
