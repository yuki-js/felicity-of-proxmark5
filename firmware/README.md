# felicity-pm5 firmware

Rust-based PM5 firmware. The current milestone is USB CDC and the host
protocol:

- Rust owns the final link and the reset entry (`pm5-system::entry!`).
- The system layer owns the power latch, the 288 MHz clock, the boot window,
  USB enumeration, LED A during boot, and the bootrom return.
- The application sees only `Services`: the USB byte pipe, the four LEDs, the
  button, time, and the reboot request.
- `pm5-protocol` implements `PING`, TLV `GET_INFO`, and
  `REBOOT_BOOTLOADER`. It is `no_std` and tested on the host.
- The AT32 SPL and the vendor USB device stack are C static libraries behind
  `at32-spl-sys` and `at32-usb-sys`.

## Layout

```text
crates/at32-spl-sys/   AT32 SPL, board C shim, vendor SPL under vendor/
crates/at32-usb-sys/   AT32 USB device library, CDC shim, descriptors
crates/pm5-hal/        hardware traits (Usb, Leds, Button, Clock, Reboot)
crates/pm5-protocol/   host frame codec, TLV GET_INFO, dispatch
crates/pm5-system/     entry!, boot, board, USB, Services
crates/pm5-app/        final binary, FelicityApp, protocol loop
```

The C shims are `crates/at32-spl-sys/shim/board.c` and
`crates/at32-usb-sys/shim/usb_cdc.c`. Vendor code is copied under each
`vendor/` directory; `reference/oldfirmware` is not compiled.

## Boot and ownership

```text
reset
  -> board: power latch, clock, GPIO, LEDs, button
  -> recovery window (3 s, LED A blink; 1 s button hold -> bootrom)
  -> USB CDC init (failure: blink status, 2 s button hold -> bootrom)
  -> Services
  -> FelicityApp::run
```

The application does not see the reset vector, the boot window, USB
enumeration, or the bootrom mechanism. It can drive all four LEDs through
`pm5_hal::Leds` and read the button through `pm5_hal::Button`. The system uses
LED A before the application starts; after that, the application owns all
four LEDs. The current application mirrors the USB configured state onto LED
A.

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

This runs the host-side `pm5-protocol` tests.

## Flash

Use `pm5flash` through the PM5 bootrom. The running application returns to
the bootrom on `REBOOT_BOOTLOADER`, or on a 2-second button hold. The bootrom
also accepts a button hold during power-up.

## Next

1. `FPGA_INFO` and `FPGA_SSC_TEST` over the FPGA JTAG/SSC path.
2. `FELICA_POLL` and the FeliCa frame parser.
3. ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
