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
oldfirmware/               C reference firmware, kept buildable
host/                      Go host CLI, proxy, and protocol tests
docs/architecture.md       layer, crate, and module boundaries
docs/protocol.md           host <-> PM5 frame format
docs/rc-s380.md            RC-S380 diagnostic reader notes
docs/for-ai-agents/        instructions for AI agents
reference/upstream-proxmark3  pinned upstream source for reference
reference/felica-rs        pinned RC-S380 / FeliCa Rust reference
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The Rust side now has the hardware-independent core:

- FeliCa parser, CRC-16/XMODEM, polling session, and false-sync/CRC recovery
  policy.
- Host protocol frame codec, command dispatch, and payload layouts.
- ISO 7816-4 short APDU encoding and decoding.

The Rust core is tested on the host. The Rust binary currently builds a
minimal `cortex-m-rt` image at `0x08004000`; the BSP, USB CDC, and FPGA loader
are the next steps.

The C firmware in `oldfirmware/` is still the image that runs on the PM5. It
implements USB CDC, `PING`, `GET_INFO`, `FPGA_INFO`, the SSC test, and
`FELICA_POLL`. Keep it buildable until the Rust firmware reaches parity.

## Build and test

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping

cd ../firmware
make test
make build
```

`make build` produces `firmware/build/firmware.bin`. The Rust image does not
implement USB yet, so do not flash it over the working C image unless you are
testing the BSP. The C image is built with:

```bash
cd oldfirmware
make
```

Once a firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
```
