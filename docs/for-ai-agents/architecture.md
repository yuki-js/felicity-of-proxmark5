# Architecture

Audience: maintainers and AI agents who change the firmware architecture.
This document records design decisions and the current structure. It is not
end-user documentation.

## Decisions

The project owner has decided:

- PM5 only. The protocols are ABF: ISO14443A, ISO14443B, and FeliCa at
  212 kbps, with ISO 7816-4 short APDUs.
- DEP and NDEF are logical layers. They are not implemented yet.
- The host command selects the protocol. Automatic detection is not
  implemented; the design must leave room for a future scan scheduler.
- The firmware is written in Rust.
- The C firmware in `reference/oldfirmware/` is a read-only reference. It is
  not built or run by the firmware or the tests.
- Tests come before porting: host tests with captured real-card data.
- The first milestone is parity with the C firmware's FeliCa and existing
  host commands. ISO14443A/B and APDU come after parity.
- The boot sequence is system work, not application work. The application
  must not see the reset vector, power latch, clock setup, USB enumeration,
  boot window, or bootrom mechanism.
- The application must still be able to use the hardware services it needs:
  USB bytes, the four LEDs, the button, time, and the reboot request.

## Layers

```text
host tools (Go)              pm5ctl, pm5flash, pm5proxy
      |
host protocol (pm5-protocol) frame codec, TLV GET_INFO, dispatch
      |
application (pm5-app)        FelicityApp, protocol loop
      |
services (pm5-system)        boot, USB byte pipe, LEDs, button, clock, reboot
      |
HAL traits (pm5-hal)         Usb, Leds, Button, Clock, Reboot
      |
system crates                at32-spl-sys, at32-usb-sys
      |
vendor C                     AT32 SPL, AT32 USB device library
```

The RF transport will be shared because the SSC byte stream, field control,
and time source are genuinely common. The protocols will not be shared.
FeliCa, ISO14443A, and ISO14443B have different framing, sync, CRC, command
sets, and error semantics. One `NfcFrame` or one `NfcProtocol` trait would
hide exactly the information the firmware needs.

## Crates

- `at32-spl-sys`: raw C ABI for the AT32 SPL and the board shim
  (`shim/board.c`). It owns the power latch, the 288 MHz clock, the GPIOs,
  the LEDs, the button, and the bootrom common area. `unsafe` stays behind
  this boundary.
- `at32-usb-sys`: raw C ABI for the vendor AT32 USB device library and the
  CDC shim (`shim/usb_cdc.c`). The C side owns the OTG2 interrupt, endpoint
  handling, and the CDC ring buffers. Rust sees a byte pipe.
- `pm5-hal`: `no_std` hardware traits. No C types and no register access.
- `pm5-protocol`: `no_std` host frame codec, TLV `GET_INFO`, command enum,
  and dispatch. It has no hardware dependency and is tested on the host.
- `pm5-system`: `no_std` system layer. It owns the reset entry macro,
  `boot`, `Application`, and `Services`. It also implements the `pm5-hal`
  traits for the board and re-exports the entry machinery.
- `pm5-app`: the final binary. It implements `Application::run`, owns the
  protocol decoder and response buffer, and names the application object.
  It does not call board init, USB init, or the bootrom directly.

The host tools stay in Go.

C code lives under the `-sys` crates, not next to Rust modules. The rules are
`vendor/` for copied vendor source and `shim/` for handwritten glue. The
project does not use `bindgen`; the FFI declarations are handwritten.

## Boot and ownership

```text
reset
  -> pm5_system::boot
       -> System::init_board (power latch, clock, GPIO, LEDs, button)
       -> boot_window (3 s, LED A blink, 1 s button hold -> bootrom)
       -> init_usb (failure: blink status, 2 s button hold -> bootrom)
       -> Services
       -> Application::run
```

`pm5-system` provides `entry!`, which expands to the `cortex-m-rt` reset
entry. The system owns the entry point; the final binary only supplies the
application value:

```rust
pm5_system::entry!(FelicityApp::new());
```

This keeps the reset vector, startup, and recovery policy out of the
application while still allowing the final crate to choose its application
type.

Before the application starts, the system owns LED A: it blinks during the
recovery window and blinks the USB status on failure. After `run` starts,
the application owns all four LEDs. The current application mirrors the USB
configured state onto LED A. The system continues to poll the button for the
2-second bootrom escape; the application may also read the same button.

## Application API

`Services` implements:

- `Usb`: non-blocking read, blocking write, and `connected`.
- `Leds`: `set(Led::A..D, on)` and `all_off`.
- `Button`: `pressed`.
- `Clock`: `delay_ms`.
- `Reboot`: `reboot_to_bootloader`.

`Services::poll` services the system-owned bootrom escape. The application
should call it once per main-loop iteration. Holding the button for two
seconds returns to the bootrom even if the application is stuck in its own
loop, as long as it keeps calling `poll`.

The application does not see the USB device stack, the boot window, the
power latch, or the C shims.

## Host protocol

The frame envelope is defined in [`protocol.md`](protocol.md). The Rust
command enum and TLV layout live in
`firmware/crates/pm5-protocol/src/command.rs` and `info.rs`; the Go command
constants live in `host/internal/protocol/frame.go`. A new command must be
added to both.

`GET_INFO` returns a versioned TLV payload. It replaced the C reference's
JSON. The Go host still accepts JSON when the first byte is `{`, so `pm5ctl`
works with both the C and Rust images during the transition.

## Testing

- `make test` in `firmware/` runs `cargo test -p pm5-protocol` on the host.
- `go test ./...` in `host/` covers the Go frame codec, TLV parser, transport,
  proxy, and flash path.
- The FeliCa parser tests will use captured real-card data: the Tsukuba
  student card poll response is the first fixture. They must cover a
  byte-aligned stream, bit-shifted streams, false syncs, and CRC failures.
  The stream is bit-reversed relative to the decoded frame because the FPGA
  emits the demodulated bits LSB first.
- When the FPGA/SSC path exists, test it with a fake `SscBus` on the host and
  with `fpga-info`/`ssc-test`/`felica-poll` diagnostics on the target.

## Memory layout

The PM5 bootrom occupies `0x08000000-0x08003fff` and jumps to
`0x08004000`. The application links at `0x08004000` with `cortex-m-rt`.
`crates/pm5-app/memory.x` reserves the last 32 bytes of RAM for the bootrom
common area and sets the initial stack pointer to `0x2007ffd8`, matching the
C firmware.

The target is `thumbv7em-none-eabi` (soft float), matching the C toolchain in
`reference/oldfirmware/`. The image is a raw `.bin`;
`firmware/tools/check_image.py` checks the stack pointer, the reset vector,
and the size before flashing.

## Rules

- Abstract the hardware, not the protocols.
- One frame type per protocol. No `NfcFrame` that erases bitrate, coding,
  sync, or CRC.
- Dispatch with typed enums, not `dyn NfcProtocol`, on the MCU.
- Protocol-specific error types. The top layer may wrap them in an enum.
- No global mutable state. A session owns its parser and response state.
- Fixed-size buffers. No allocator in the firmware.
- No panics in parsers. Malformed input resets the parser.
- The host protocol envelope is shared; payloads are per command.
- Command numbers and payload layouts are kept in sync with the Go host.
- Keep `pm5-hal` and `pm5-protocol` free of C types and `unsafe`.
- Keep the boot sequence in `pm5-system`; add application-visible hardware
  through `Services` and `pm5-hal`, not by reaching into the C shims.

## USB decision

The AT32 vendor USB device stack is used on OTG2 behind `at32-usb-sys`. It
enumerates as `9ac4:4b8f PM5 Felicity`, and the CDC shim exposes a byte pipe.
The PM5 frame and command protocol stay in Rust.

The vector table uses the PAC name `OTGFS2` (IRQ 93); the vendor header uses
`OTGFS2_IRQHandler`. The C shim provides a strong `OTGFS2` symbol so the
interrupt reaches `usbd_irq_handler`.

A native Rust USB stack is still possible later. It is not required for
parity, and replacing a working enumeration path before the RF work would
add risk without helping the card protocols.

## Migration order

1. Port the pure protocol logic to Rust and test it on the host. Done for the
   host frame and TLV info.
2. Build a `cortex-m-rt` image at `0x08004000`. Done.
3. Implement the BSP: clock/PLL, power latch, GPIO. Done.
4. Implement USB CDC. Done with the vendor C stack behind a byte pipe.
5. Wire the host protocol and reach parity with `PING`, `GET_INFO`, and
   `REBOOT_BOOTLOADER`. Done.
6. Implement `FPGA_INFO` and `FPGA_SSC_TEST`: FPGA bitstream load, JTAG
   IDCODE/USERCODE, SSC/DMA capture.
7. Implement `FELICA_POLL` and the FeliCa frame parser. Reach parity with the
   C reference.
8. Add ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
9. Delete `reference/oldfirmware/` only after the Rust firmware has been
   stable on the real PM5.
