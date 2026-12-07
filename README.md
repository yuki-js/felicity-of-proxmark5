# felicity-of-proxmark5

PM5-only ABF reader: FeliCa, ISO14443A, and ISO14443B. Proxmark5 最高の瞬間.

## Scope

- Proxmark5 (AT32F435) only.
- FeliCa at 212 kbps.
- ISO14443A and ISO14443B at 106 kbps.
- ISO 7816-4 short APDUs for ISO14443B cards.
- BWM (BLE/WiFi) and battery management for the standalone FeliCa emulator.
- DEP and NDEF are logical layers; they are not implemented yet.
- No Proxmark3 compatibility, LF, iCLASS, Legic, ISO15693, or CEP.

## Layout

```text
firmware/                  Rust firmware workspace
  platform/               hardware and boot layer
    at32-spl-sys/         AT32 SPL and the thin SPL glue
    at32-usb-sys/         AT32 USB device library and the CDC shim
    pm5-platform-api/     application-facing Platform and capability traits
    pm5-fpga-sys/         FPGA bitstream, Gowin JTAG, generic HF transport
    pm5-system/           entry, boot, Rust board sequence, USB, Services
  application/            host protocol and application logic
    pm5-protocol/         host frame codec, TLV info, dispatch, payloads
    pm5-felica/           FeliCa frames, parser, and target profile
    pm5-app/              application library and command loop
  pm5-firmware/           final image, memory.x, entry! invocation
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
reference/felica-users-manual-unofficial  FeliCa users manual (read-only)
tools/check_image.py       firmware image sanity check
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The Rust firmware now:

- Enumerates as `9ac4:4b8f PM5 Felicity` over USB CDC.
- Answers `PING`, TLV `GET_INFO`, `POWER_OFF`, and `REBOOT_BOOTLOADER`.
- Loads the 221 KB PM5 FPGA bitstream over Gowin JTAG.
- Answers `FPGA_INFO` with the Gowin IDCODE, USERCODE, and status.
- Runs `FPGA_SSC_TEST` in HF reader, sniff, and probe modes.
- Implements `FELICA_POLL`: the application builds the 212 kbps polling
  request, the system sends it through a generic ISO18092 transport, and
  `pm5-felica` parses the raw SSC window.
- Owns the board power latch, clock tree, LEDs, button, delay, and bootrom
  reset in Rust (`pm5-system/src/board.rs`). The C shim only wraps SPL
  functions, GPIO macros, and bitfields.
- Powers off when the application button is held for one second and
  released, or when the host sends `POWER_OFF`. The application no longer
  uses a button hold to enter the bootrom.
- Keeps the boot sequence in `pm5-system`. `pm5-app` is a library, and
  `pm5-firmware` is the final image that names the application.

The FeliCa parser passes the captured Tsukuba card tests and a live raw SSC
window regression. On the PM5, `FELICA_POLL` returned the same response 10
times out of 10:

```text
status=0 state=5 len=22 crc=true
idm=01 13 03 00 e2 23 26 03
pmm=03 32 42 82 82 47 aa ff
```

`POWER_OFF` and the one-second button power-off were verified on the PM5.
The USB command removed the device from the USB bus after the response.
`board_delay_ms` uses SysTick on AHB/8, so the main loop runs at about 10.1 ms
and the button threshold is the intended one second.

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

`make build` builds `pm5-firmware`. The output location follows
`firmware/.cargo/config.toml` (`build.target-dir`; default
`/tmp/opencode/felicity-pm5-firmware-target`), producing
`<target-dir>/thumbv7em-none-eabi/release/felicity-pm5.bin`, linked at
`0x08004000`.

Once a firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 fpga-info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test probe
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 power-off
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
```

`power-off` intentionally removes the USB device. Use it only when you are
ready to power the PM5 on again. The application button also powers off: hold
it for one second until the four LEDs blink, then release.

## Next

1. Add FeliCa read/write commands.
2. ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
