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
  crates/pm5-hal/          hardware traits and service types
  crates/pm5-protocol/     host frame codec, TLV info, dispatch, payloads
  crates/pm5-felica/       FeliCa polling frame parser and CRC
  crates/pm5-fpga-sys/     FPGA bitstream, Gowin JTAG, SSC C shim
  crates/pm5-system/       entry, boot, board, USB, Services
  crates/pm5-app/          application library and command loop
  crates/pm5-firmware/     final image, memory.x, entry! invocation
host/                      Go host CLI, proxy, and protocol tests
reference/oldfirmware/     C reference firmware (read-only)
docs/for-ai-agents/        design, protocol, and lab notes for AI agents
  architecture.md          layer, crate, and module boundaries
  protocol.md              host <-> PM5 frame and TLV layout
  felica-capture.md        captured Tsukuba card response
  rc-s380.md               RC-S380 diagnostic notes
  dejima-access.md         dejima procedure
reference/upstream-proxmark3  pinned upstream source for reference
reference/felica-rs        pinned RC-S380 / FeliCa Rust reference
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The Rust firmware now:

- Enumerates as `9ac4:4b8f PM5 Felicity` over USB CDC.
- Answers `PING`, TLV `GET_INFO`, `POWER_OFF`, and `REBOOT_BOOTLOADER`.
- Loads the 221 KB PM5 FPGA bitstream over Gowin JTAG.
- Answers `FPGA_INFO` with the Gowin IDCODE, USERCODE, and status.
- Runs `FPGA_SSC_TEST` in FeliCa, sniff, probe, poll, probe-poll, and tx-probe
  modes.
- Implements `FELICA_POLL`: it sends the 212 kbps polling request, captures
  the raw SSC window, and parses it in Rust with the `pm5-felica` state
  machine.
- Powers off when the application button is held for one second and
  released, or when the host sends `POWER_OFF`. The application no longer
  uses a button hold to enter the bootrom.
- Keeps the boot sequence in `pm5-system`. `pm5-app` is a library, and
  `pm5-firmware` is the final image that names the application.

The FeliCa parser passes the captured Tsukuba card tests. On the current PM5
session, the FPGA and SSC paths run. `ssc-test tx-probe` shows a modulated
envelope while the poll is transmitted, so the reader drives the field.
`ssc-test poll` returns 512 zero bytes after the poll, and
`ssc-test probe-poll` shows a steady envelope with a spread of about 5, so the
card is not answering. Check the card position and the HF antenna connection
before changing the parser or the FPGA sequence.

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

`make build` builds `pm5-firmware` and produces
`firmware/build/felicity-pm5.bin`, linked at `0x08004000`.

Once a firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 fpga-info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test probe
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test tx-probe
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 power-off
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
```

`power-off` intentionally removes the USB device. Use it only when you are
ready to power the PM5 on again. The application button also powers off: hold
it for one second until the four LEDs blink, then release.

## Next

1. Confirm the HF antenna connection and the card position, then rerun
   `ssc-test probe-poll` and `felica-poll`.
2. Add FeliCa read/write commands after polling works on the card.
3. ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
