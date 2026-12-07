# felicity-pm5 firmware

Rust-based PM5 firmware. The current milestone covers USB CDC, the host
protocol, the FPGA bitstream, the SSC link, and the FeliCa polling path:

- `pm5-firmware` is the final image crate. It owns `memory.x`, the linker
  entry, and the flashable `felicity-pm5.bin`.
- `pm5-system` is the system layer. It owns the power latch, the 288 MHz
  clock, the boot window, USB enumeration, LED A during boot, the bootrom
  return, and the reset entry macro. The board sequence is Rust in
  `pm5-system/src/board.rs`.
- `pm5-app` is a library. It runs against the `Platform` trait and owns the
  host command loop. It builds the FeliCa polling request and parses the
  reply. It does not own the reset entry or the memory layout.
- `pm5-platform-api` is the application-facing capability contract. It
  contains the `Platform` trait and the individual hardware capability
  traits, with no C types, register access, or `unsafe`.
- `pm5-protocol` implements `PING`, TLV `GET_INFO`, `POWER_OFF`,
  `REBOOT_BOOTLOADER`, `FPGA_INFO`, `FPGA_SSC_TEST`, `FELICA_POLL`,
  `FELICA_EMULATE`, and `FPGA_SET_PWM` dispatch.
- `pm5-felica` is a `no_std` FeliCa frame builder, parser, and fixed target
  profile. It builds the polling request with preamble, timeslot, and CRC,
  parses the LSB-first SSC stream with sync search, both polarities, CRC, and
  false syncs, and answers Request Service, Request Response, and Read Without
  Encryption.
- `pm5-fpga-sys` embeds the 221 KB PM5 FPGA bitstream and owns the generic
  ISO18092 HF transport: field on/off, raw SSC transmit, capture, and target
  listen/send. The HF/SSC implementation is Rust; the C file contains only
  compile-time layout asserts.
- `at32-spl-sys` keeps the AT32 SPL and a thin `spl_glue.c` for GPIO macros,
  bitfields, and the PWC/flash inline helpers. `at32-usb-sys` keeps the
  vendor USB device stack behind a CDC shim.

## Layout

```text
platform/at32-spl-sys/   AT32 SPL and the thin SPL glue under shim/
platform/at32-usb-sys/   AT32 USB device library, CDC shim, descriptors
platform/pm5-platform-api/ application-facing Platform and capability traits
platform/pm5-fpga-sys/   FPGA bitstream, Gowin JTAG, generic HF transport
platform/pm5-system/     entry!, boot, board, USB, Services
application/pm5-protocol/ host frame codec, TLV GET_INFO, dispatch, payloads
application/pm5-felica/  FeliCa frames, parser, and target profile
application/pm5-app/     application library, FelicityApp, command loop
pm5-firmware/            final binary, memory.x, entry! invocation
```

The C shims are `platform/at32-spl-sys/shim/spl_glue.c`,
`platform/at32-usb-sys/shim/usb_cdc.c`, and the static-assert file under
`platform/pm5-fpga-sys/shim/`. They only wrap SPL functions, GPIO macros,
bitfields, vendor callbacks, and register access. Vendor code is copied under
each `vendor/` directory; `reference/oldfirmware` is not compiled.

## Boot and ownership

```text
reset
  -> pm5-system: board, power latch, clock, GPIO, LEDs, button
  -> recovery window (3 s, LED A blink; 1 s button hold -> bootrom)
  -> USB CDC init (failure: blink status, 2 s button hold -> bootrom)
  -> Services
  -> pm5-app: FelicityApp::run
```

`pm5-firmware/src/main.rs` keeps the reset entry, and `src/app.rs` is the
composition root that creates `FelicityApp` and runs it with `Services`:

```rust
mod app;

pm5_system::entry!(app::run);
```

The application sees `Services`: USB bytes, all four LEDs, the button, time,
reboot, power-off, FPGA access, and the FeliCa capture. The FPGA bitstream is loaded on
first use; `FPGA_INFO` reads the Gowin IDCODE, USERCODE, and status.

## Build

```sh
rustup target add thumbv7em-none-eabi
make build
```

The output location follows `.cargo/config.toml` (`build.target-dir`; default
`/tmp/opencode/felicity-pm5-firmware-target`), producing
`<target-dir>/thumbv7em-none-eabi/release/felicity-pm5.bin`, linked at
`0x08004000`.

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
pm5ctl ssc-test sniff
pm5ctl ssc-test probe
pm5ctl ssc-test listen
pm5ctl felica-poll
pm5ctl felica-emulate 2
pm5ctl power-off   # deliberately cuts power; use only when ready to power on again
```

`ssc-test felica` is the HF reader/listen mode without a poll. `ssc-test sniff`
and `ssc-test probe` are the passive and envelope diagnostics. `ssc-test
listen` puts the FPGA in ISO18092 target mode without a reader field and
captures the external reader's polling request. `felica-poll` builds the
polling request in the application and parses the reply. `felica-emulate`
listens as a target and answers polling requests with a fixed IDm and PMm.
The optional second argument is a signed slot-0 offset in SSC ticks for
timing calibration.

## Status

The host and firmware paths are implemented. The FeliCa parser passes the
captured-card tests and a live 32-byte SSC window regression. On the PM5,
`FELICA_POLL` returned the same response 10 times out of 10:

```text
status=0 state=5 len=22 crc=true
idm=01 13 03 00 e2 23 26 03
pmm=03 32 42 82 82 47 aa ff
```

After the re-architecture, the application builds the polling request and
`pm5-fpga-sys` only moves raw SSC bytes. The board power latch, clock tree,
LEDs, button, and delay are Rust in `pm5-system`. The refactored image was
flashed and verified with three consecutive polls.

The FeliCa response window is now 16 KB of SSC samples, about 1.8 s. With
the RC-S380 emulator, the PM5 read the emulated card once:

```text
status=0 state=5 len=22 crc=true
idm=01 23 45 67 89 ab cd ef
pmm=00 01 ff ff ff ff ff ff
```

The RC-S380 response goes through USB and userspace, so the wider window
lets it arrive before `field_off`.

The reader's BOOST PWM default is now 0x400. The FPGA default 0x800 left the
field at the threshold: with the student card in range, 0x800 gave 0/10 and
0x400 gave 20/20. After the default change, a reboot gave 10/10 without a
runtime PWM command. The `pwm` command remains for calibration.

The target path receives the RC-S380 polling request and sends a polling
response. With the PM5 in the same orientation as the student card, a 2
second run returned 138 requests and 138 responses. The RC-S380 accepted all
138 (`ok=138 fail=485`); the 485 failures were outside the emulation window.
The earlier failures were the antenna orientation, not the frame parser or
the slot arithmetic.

`POWER_OFF` and the one-second button power-off are implemented and verified.
The USB command removed the device from the USB bus after the response. The
button starts the four-LED blink after one second and powers off after
release. `board_delay_ms` uses SysTick on AHB/8, so the main loop is about
10.1 ms and the button timing is the intended one second.

## Next

1. Add FeliCa read/write commands.
2. Add ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
