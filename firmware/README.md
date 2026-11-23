# felicity-pm5 firmware

Rust-based PM5 firmware. The first milestone is deliberately small:

- Rust owns the final link (`cortex-m-rt` vector table and startup).
- Board power latch, 288 MHz clock, LED A blink.
- The AT32 SPL is a C static library behind `at32-spl-sys`'s C shim.
- No USB, protocol, or FeliCa yet. Those come next.

## Layout

```text
crates/at32-spl-sys/   raw C ABI, C shim, vendor AT32 SPL under vendor/
crates/pm5-hal/        hardware traits (Led, Clock, Reboot)
crates/pm5-system/     board, clock, power; implements pm5-hal
crates/pm5-app/        binary, main, LED blink
```

The C shim is `crates/at32-spl-sys/shim/board.c`. The vendor SPL is copied
under `crates/at32-spl-sys/vendor/at32_sys`; `reference/oldfirmware` is not
compiled.

## Build

```sh
rustup target add thumbv7em-none-eabi
make build
```

The output is `build/felicity-pm5.bin`, linked at `0x08004000`. It blinks
LED A: on for 200 ms, off for 800 ms.

Flash it with the existing `pm5flash` through the PM5 bootrom. This image
does not enumerate USB yet, so the host cannot talk to it. The next step is
`at32-usb-sys` and USB CDC.

## Next

1. USB CDC enumeration and echo.
2. TLV `GET_INFO`, `PING`, `REBOOT_BOOTLOADER` in `pm5-protocol`.
3. FPGA/SSC and FeliCa after the USB/protocol base is stable.
