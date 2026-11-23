# PM5 Rust firmware

PM5-only firmware for FeliCa, ISO14443A, and ISO14443B (ABF). This
directory is the Rust implementation. The first milestone is parity with
the C firmware's FeliCa and host-command behavior; ABF comes after that.
The previous C firmware is kept in `reference/oldfirmware/` as a read-only
reference. Do not build or run it.

## Layout

- `core/` is `pm5-core`: `no_std`, `#![forbid(unsafe_code)]`, and free of
  hardware access. It contains the FeliCa parser and polling session, the
  host protocol codec and dispatcher, and the RF traits that the BSP will
  implement.
- `app/` is `pm5-firmware`: the binary. It currently contains only the
  `cortex-m-rt` entry point and a `wfi` loop. The BSP and USB CDC are the
  next step.
- `tools/check_image.py` validates the raw image before flashing.

The layer boundary is described in `docs/for-ai-agents/architecture.md`. In
short, the RF transport is shared, but each protocol keeps its own frame
parser, commands, and errors. The protocol is selected by the host command; there
is no automatic protocol detection.

## Build and test

```sh
rustup target add thumbv7em-none-eabi
make test          # host tests for pm5-core
make build         # ELF for thumbv7em-none-eabi and build/smoke.bin
```

The target is `thumbv7em-none-eabi` (soft float) to match the C toolchain
used by `reference/oldfirmware/`. The image is linked at `0x08004000` because the
PM5 bootrom occupies the first 16 KiB of flash.

The current `make build` output is `build/smoke.bin`. It is not a flashable
firmware: it contains the vector table and a `wfi` loop only. The real image
will use the same bootrom path once the BSP and USB are wired.

## Status

- FeliCa parser, CRC-16/XMODEM, polling request/response, and the
  false-sync/CRC recovery policy are ported and covered by host tests.
- The host protocol frame codec, commands, `PING`, `GET_INFO`,
  `REBOOT_BOOTLOADER`, `FELICA_POLL`, `FPGA_INFO`, and `FPGA_SSC_TEST`
  dispatch are ported and tested with fake handlers.
- The BSP, USB CDC, FPGA loader, and the FeliCa hardware sequence are not
  ported yet. The first milestone is parity with the C firmware; ISO14443A/B
  and APDU come after that.

## Migration notes

The C firmware in `reference/oldfirmware/` is a read-only reference. Do not build, run,
or add tests that compile it. Delete it when the Rust firmware reaches parity
and answers `PING` over USB.
