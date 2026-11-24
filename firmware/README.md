# felicity-pm5 firmware

Rust-based PM5 firmware. The current milestone covers USB CDC, the host
protocol, the FPGA bitstream, the SSC link, and the FeliCa polling path:

- `pm5-firmware` is the final image crate. It owns `memory.x`, the linker
  entry, and the flashable `felicity-pm5.bin`.
- `pm5-system` is the system layer. It owns the power latch, the 288 MHz
  clock, the boot window, USB enumeration, LED A during boot, the bootrom
  return, and the reset entry macro.
- `pm5-app` is a library. It implements `Application::run` and the host
  command loop. It does not own the reset entry or the memory layout.
- `pm5-protocol` implements `PING`, TLV `GET_INFO`, `REBOOT_BOOTLOADER`,
  `FPGA_INFO`, `FPGA_SSC_TEST`, and `FELICA_POLL` dispatch.
- `pm5-felica` is a `no_std` FeliCa frame parser. It handles the LSB-first
  SSC stream, sync at a bit offset, both polarities, the CRC, and false
  syncs. It is tested on the host with the captured Tsukuba card response.
- `pm5-fpga-sys` embeds the 221 KB PM5 FPGA bitstream and owns the Gowin
  JTAG loader, the FPGA command SPI, and the SSC/DMA capture.
- `at32-spl-sys` and `at32-usb-sys` keep the AT32 SPL and the vendor USB
  device stack behind handwritten C shims.

## Layout

```text
crates/at32-spl-sys/   AT32 SPL, board C shim, vendor SPL under vendor/
crates/at32-usb-sys/   AT32 USB device library, CDC shim, descriptors
crates/pm5-hal/        hardware traits and small service types
crates/pm5-protocol/   host frame codec, TLV GET_INFO, dispatch, payloads
crates/pm5-felica/     FeliCa polling frame parser and CRC
crates/pm5-fpga-sys/   FPGA bitstream, Gowin JTAG, FPGA/SSC C shim
crates/pm5-system/     entry!, boot, board, USB, Services
crates/pm5-app/        application library, FelicityApp, command loop
crates/pm5-firmware/   final binary, memory.x, entry! invocation
```

The C shims are `crates/at32-spl-sys/shim/board.c`,
`crates/at32-usb-sys/shim/usb_cdc.c`, and the files under
`crates/pm5-fpga-sys/shim/`. Vendor code is copied under each `vendor/`
directory; `reference/oldfirmware` is not compiled.

## Boot and ownership

```text
reset
  -> pm5-system: board, power latch, clock, GPIO, LEDs, button
  -> recovery window (3 s, LED A blink; 1 s button hold -> bootrom)
  -> USB CDC init (failure: blink status, 2 s button hold -> bootrom)
  -> Services
  -> pm5-app: FelicityApp::run
```

`pm5-firmware/src/main.rs` is only:

```rust
pm5_system::entry!(FelicityApp::new());
```

The application sees `Services`: USB bytes, all four LEDs, the button, time,
reboot, power-off, FPGA access, and the FeliCa capture. The FPGA bitstream is loaded on
first use; `FPGA_INFO` reads the Gowin IDCODE, USERCODE, and status.

## Build

```sh
rustup target add thumbv7em-none-eabi
make build
```

The output is `build/felicity-pm5.bin`, linked at `0x08004000`.

## Test

```sh
make test
```

This runs the host-side `pm5-felica` and `pm5-protocol` tests.

## Flash and diagnostics

Use `pm5flash` through the PM5 bootrom. The application returns to the
bootrom on `REBOOT_BOOTLOADER`. Holding the application button for one second
starts the four-LED blink; releasing it powers off. The bootrom also accepts a
button hold during power-up.

After flashing:

```sh
pm5ctl ping
pm5ctl info
pm5ctl fpga-info
pm5ctl ssc-test felica
pm5ctl ssc-test probe
pm5ctl ssc-test poll
pm5ctl ssc-test probe-poll
pm5ctl ssc-test tx-probe
pm5ctl felica-poll
pm5ctl power-off   # deliberately cuts power; use only when ready to power on again
```

`ssc-test poll` sends one FeliCa poll and returns the raw SSC window.
`ssc-test probe-poll` sends one poll and returns the envelope window around
the largest change. `ssc-test tx-probe` streams the envelope while the poll
is transmitted. These distinguish "no card in the field" from "the reader is
not transmitting" and from "the demodulator or SSC path is not producing
bits".

## Status

The host and firmware paths are implemented and the FeliCa parser passes the
captured-card tests. `POWER_OFF` and the one-second button power-off are
implemented. The actual power cut has not been exercised on the active PM5
because it intentionally removes the USB device. Verify it separately.

On the current PM5 session, `FPGA_INFO` and all SSC test modes run. `ssc-test tx-probe` shows a modulated envelope while the poll is
transmitted, so the reader path is driving the field. `ssc-test poll` returns
512 zero bytes after the poll, and `ssc-test probe-poll` shows a steady
envelope with a spread of about 5, so the card is not answering. Check the
card position and the HF antenna connection before changing the parser or the
FPGA sequence.

## Next

1. Confirm the HF antenna connection and the card position, then rerun
   `ssc-test probe-poll` and `felica-poll`.
2. Add FeliCa read/write commands after polling works on the card.
3. Add ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
