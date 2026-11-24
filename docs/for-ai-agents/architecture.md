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
  USB bytes, the four LEDs, the button, time, the reboot request, and the
  power-off request.
- The application button is power-off only: hold for one second, release.
  The bootrom is entered with `REBOOT_BOOTLOADER` or the power-up button.

## Layers

```text
host tools (Go)              pm5ctl, pm5flash, pm5proxy
      |
host protocol (pm5-protocol) frame codec, TLV GET_INFO, dispatch, payloads
      |
application (pm5-app)        FelicityApp, command loop, FeliCa parser use
      |
platform API (pm5-platform-api) Platform, Usb, Leds, Button, Clock, ...
      |
platform services (pm5-system) boot, USB, LEDs, button, clock, reboot, power, FPGA, HF
      |
system crates                at32-spl-sys, at32-usb-sys, pm5-fpga-sys
      |
vendor C                     AT32 SPL, AT32 USB, Gowin JTAG, SPL glue
```

`pm5-app` depends on `pm5-platform-api`; `pm5-system` depends on and
implements it. `pm5-firmware` is the composition root: it depends on both
`pm5-app` and `pm5-system`, links them, and owns `memory.x`.

The RF transport will be shared because the SSC byte stream, field control,
and time source are genuinely common. The protocols will not be shared.
FeliCa, ISO14443A, and ISO14443B have different framing, sync, CRC, command
sets, and error semantics. One `NfcFrame` or one `NfcProtocol` trait would
hide exactly the information the firmware needs.

## Crates

- `at32-spl-sys`: raw C ABI for the AT32 SPL and a thin `shim/spl_glue.c`.
  The glue only wraps GPIO macros, bitfields, and the PWC/flash inline
  helpers. The power latch, clock tree, GPIO sequencing, LEDs, button, delay,
  and bootrom common area are Rust in `pm5-system`. `unsafe` stays behind
  this boundary.
- `at32-usb-sys`: raw C ABI for the vendor AT32 USB device library and the
  CDC shim (`shim/usb_cdc.c`). The descriptor bytes and the OTG2 PB14/PB15
  pin mux are Rust in `src/descriptors.rs` and `src/usb_pins.rs`; the C side
  owns the vendor USB stack, the OTG interrupt, endpoint handling, and the
  CDC ring buffers. Rust sees a byte pipe. The Rust GPIO setup mirrors the
  vendor short-enum layout: `gpio_init_type` is 8 bytes, one `u32` pin mask
  followed by four `u8` enum fields.
- `pm5-platform-api`: the application-facing platform contract. It contains
  the `Platform` trait and the individual capability traits. It has no C
  types, register access, or `unsafe`.
- `pm5-protocol`: `no_std` host frame codec, TLV `GET_INFO`, command enum,
  and dispatch. It has no hardware dependency and is tested on the host.
- `pm5-system`: `no_std` platform layer. It owns the reset entry macro,
  `boot`, `Services`, and the Rust board sequence in `src/board.rs`. It
  implements the `pm5-platform-api` traits, including the generic ISO18092
  field/transceive transport, and re-exports the entry machinery.
- `pm5-felica`: `no_std` FeliCa frame builder, parser, and fixed target
  profile. It builds the polling preamble, frame, timeslot, and CRC, follows
  the C reference parser (LSB-first SSC bytes, sync at a bit offset, both
  polarities, false-sync resets, and the polling response checks), and builds
  the target responses for Request Service, Request Response, and Read Without
  Encryption. It has no hardware dependency and is tested on the host.
- `pm5-fpga-sys`: the FPGA/HF layer. It embeds the 221 KB bitstream, owns the
  Gowin JTAG loader, the FPGA command SPI, and the SSC/DMA capture. The board
  pins, SPI3/SPI4 setup, command SPI, SSC clock, DMA/TMR setup, reader
  transport, target transport, diagnostics, and PWM cache are Rust modules;
  `shim/fpga_ssc.c` now contains only compile-time layout asserts. The Gowin
  JTAG bit-banger remains vendor C. Its Rust API is a generic ISO18092
  field/transceive transport; it knows nothing about FeliCa frames.
- `pm5-app`: the application library. It runs against `Platform`, owns the
  protocol decoder and response buffer, builds the FeliCa polling request,
  parses the capture with `pm5-felica`, and runs the FeliCa target loop. It
  does not depend on `pm5-system`, own the reset entry, or own the memory
  layout.
- `pm5-firmware`: the composition root and final image crate. It owns
  `memory.x`, creates `FelicityApp`, and calls
  `pm5_system::entry!(app::run)`. `make build` targets this crate, not
  `pm5-app`.

The host tools stay in Go.

C code lives under the `-sys` crates, not next to Rust modules. The rules are
`vendor/` for copied vendor source and `shim/` for handwritten glue. The
project does not use `bindgen`; the FFI declarations are handwritten.

A shim function may only call vendor code, access a register, wrap an inline
or bitfield operation, or convert a type. Frame layouts, command numbers, CRC,
state machines, retries, and timing policy stay in Rust. The FeliCa polling
request and CRC used to live in `fpga_ssc.c`; they now live in `pm5-felica`
and `pm5-app`.

## Boot and ownership

```text
reset
  -> pm5_system::boot
       -> System::init_board (power latch, clock, GPIO, LEDs, button)
       -> boot_window (3 s, LED A blink, 1 s button hold -> bootrom)
       -> init_usb (failure: blink status, 2 s button hold -> bootrom)
       -> Services
       -> pm5-firmware composition root
       -> FelicityApp::run
```

`pm5-system` provides `entry!`, which expands to the `cortex-m-rt` reset
entry. The system owns the entry point; `pm5-firmware` is the only crate that
names the application value:

```rust
pm5_system::entry!(FelicityApp::new());
```

The AT32F435 external interrupt table is Rust in
`pm5-system/src/vector.rs`. It has 115 slots for IRQ 0 to 114, including the
reserved slots that the vendor startup file leaves zero.
`pm5-firmware/device.x` provides every handler name as a weak alias for
`DefaultHandler` through `cortex-m-rt`'s `device` feature, so a handler is
added by defining the same symbol in Rust or C. The project no longer uses
`at32f4xx-pac`.

`pm5-app` is a library. The firmware image crate exists so that the
application does not own the reset vector, the linker script, or the flash
layout, and so that the build target is the image rather than the application
logic.

This keeps the reset vector, startup, and recovery policy out of the
application while still allowing the final crate to choose its application
type.

Before the application starts, the system owns LED A: it blinks during the
recovery window and blinks the USB status on failure. After `run` starts,
the application owns all four LEDs. The current application mirrors the USB
configured state onto LED A. The system polls the button for the one-second
power-off: at one second the four LEDs blink, and releasing the button powers
off. There is no application-level button hold for the bootrom. The bootrom
is entered with `REBOOT_BOOTLOADER`, the power-up button, the 3-second boot
window, or the USB-error loop.

## Application API

`Services` implements:

- `Usb`: non-blocking read, blocking write, and `connected`.
- `Leds`: `set(Led::A..D, on)` and `all_off`.
- `Button`: `pressed`.
- `Clock`: `delay_ms`.
- `Reboot`: `reboot_to_bootloader`.
- `Power`: `power_off`.
- `Fpga`: `fpga_info` (loads the bitstream if needed), `ssc_test`, and
  `set_pwm` for the PM5 BOOST PWM low-count.
- `Iso18092`: `field_on`, `field_off`, and `transceive`. The application
  supplies the preamble, frame, and trailing bytes; the system only moves raw
  SSC bytes. The system does not depend on `pm5-felica`. `FELICA_POLL` uses a
  16 KB receive buffer, which keeps the field on for about 1.8 s so a card
  emulator can answer through its USB round trip.
- `FelicaTarget`: `target_start`, `target_read`, `target_clock`,
  `target_send_at`, and `target_stop`. The application owns the polling
  request parser, response builder, and slot-0 timing. The system starts
  target listen mode, reads one SSC byte with the TMR2 clock, waits for the
  caller's start clock, sends the caller's bytes by load modulation, and
  returns to listen.

The FeliCa target answers a fixed card profile: IDm
`0123456789abcdef`, PMm `0001ffffffffffff`, and System code 0x0123. The
system code is the test value used by the RC-S380 emulator, not a claim that
the profile is a real card from that system. The Polling path accepts `0xFF`
wildcard bytes and a specific 0x0123 request; a Request Code 0x01 response
returns 0x0123. Request Service, Request Response, and Read Without
Encryption are answered; Request Service and Read Without Encryption use the
profile services 0x000B (read only, Blocks 0-1) and 0x0009 (read/write,
Blocks 0-3; writes are not implemented). The application owns the command
dispatch, the response frames, and the CRC; the system only moves SSC bytes.
`tools/rcs380 raw <hex>` sends one raw FeliCa packet from the RC-S380 reader
and prints the raw response, which checks these commands without a physical
card.

`Services::poll` services the system-owned button. The application should
call it once per main-loop iteration. Holding the button for one second
starts the four-LED blink, and releasing it powers off. A new press during
the 100 ms release check cancels the power-off. The application does not use
the button for the bootrom.

The application does not see the USB device stack, the boot window, the
power latch, or the C shims.

## Host protocol

The frame envelope is defined in [`protocol.md`](protocol.md). The Rust
command enum and TLV layout live in
`firmware/application/pm5-protocol/src/command.rs` and `info.rs`; the Go command
constants live in `host/internal/protocol/frame.go`. A new command must be
added to both.

`GET_INFO` returns a versioned TLV payload. It replaced the C reference's
JSON. The Go host still accepts JSON when the first byte is `{`, so `pm5ctl`
works with both the C and Rust images during the transition.

## Testing

- `make test` in `firmware/` runs `cargo test -p pm5-felica -p pm5-protocol`
  on the host.
- `go test ./...` in `host/` covers the Go frame codec, TLV parser, transport,
  proxy, and flash path.
- The FeliCa tests cover the polling request builder (preamble, system code,
  timeslot, CRC) and the parser with the captured Tsukuba card response:
  byte-aligned streams, bit-shifted streams, both polarities, false syncs,
  and CRC failures. The stream is bit-reversed relative to the decoded frame
  because the FPGA emits the demodulated bits LSB first.
- `POWER_OFF` dispatch is tested on the host. The USB power-off was exercised
  on the PM5: the command returned, the device disappeared from USB, and the
  button path powered off after a one-second hold and release.
- The live FeliCa capture is a regression test: a 32-byte SSC window with a
  long leading `0xff` run parses to the Tsukuba card IDm and PMm.
- The FPGA/SSC path is tested on the target with `fpga-info`, `ssc-test`
  (HF reader, sniff, probe), and `felica-poll`. `felica-poll` is the
  end-to-end test: the application builds the request, the system moves the
  bytes, and `pm5-felica` parses the reply.
- The FeliCa target is tested with the RC-S380 as the reader. The PM5 counts
  the requests it answers, and `rcs380 raw` checks Request Service, Request
  Response, and Read Without Encryption against the fixed profile.
- The board Rust sequence is verified by booting the image, USB enumeration,
  `PING`, `info`, and `felica-poll` on the PM5.

## Memory layout

The PM5 bootrom occupies `0x08000000-0x08003fff` and jumps to
`0x08004000`. The image links at `0x08004000` with `cortex-m-rt`.
`pm5-firmware/memory.x` reserves the last 32 bytes of RAM for the
bootrom common area and sets the initial stack pointer to `0x2007ffd8`,
matching the C firmware. The 221 KB FPGA bitstream is linked into `.rodata`,
so the image is about 246 KB.

The target is `thumbv7em-none-eabi` (soft float), matching the C toolchain in
`reference/oldfirmware/`. The image is a raw `.bin`;
`tools/check_image.py` checks the stack pointer, the reset vector,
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
- Keep `pm5-platform-api` and `pm5-protocol` free of C types and `unsafe`.
- Keep the boot sequence in `pm5-system`; add application-visible hardware
  through `Platform` and `Services`, not by reaching into the C shims.
- `pm5-app` must not depend on `pm5-system`; the composition root belongs in
  `pm5-firmware`.
- Keep `pm5-app` a library. `pm5-firmware` owns the reset entry, `memory.x`,
  and the final image. Build `pm5-firmware`, not `pm5-app`.

## USB decision

The AT32 vendor USB device stack is used on OTG2 behind `at32-usb-sys`. It
enumerates as `9ac4:4b8f PM5 Felicity`, and the CDC shim exposes a byte pipe.
The PM5 frame and command protocol stay in Rust.

The USB interrupt is the vendor name `OTGFS2_IRQHandler` (IRQ 93). The slot
in `pm5-system/src/vector.rs` names it, and the C shim defines that symbol
through `OTG_IRQ_HANDLER`, so the interrupt reaches `usbd_irq_handler`.

A native Rust USB stack is still possible later. It is not required for
parity, and replacing a working enumeration path before the RF work would
add risk without helping the card protocols.

## Migration order

1. Port the pure protocol logic to Rust and test it on the host. Done for the
   host frame and TLV info.
2. Build a `cortex-m-rt` image at `0x08004000`. Done.
3. Implement the BSP: clock/PLL, power latch, GPIO. Done. The board sequence
   is now Rust in `pm5-system/src/board.rs`; the C side keeps only SPL glue.
4. Implement USB CDC. Done with the vendor C stack behind a byte pipe.
5. Wire the host protocol and reach parity with `PING`, `GET_INFO`, and
   `REBOOT_BOOTLOADER`. Done.
6. Implement `FPGA_INFO` and `FPGA_SSC_TEST`: FPGA bitstream load, JTAG
   IDCODE/USERCODE, SSC/DMA capture. Done and verified on the PM5.
7. Implement `POWER_OFF` and the one-second button power-off. Done and
   verified on the PM5. The USB command removed the device; the button holds
   the intended one second after the SysTick delay fix.
8. Implement `FELICA_POLL` and the FeliCa frame parser. Done and verified on
   the PM5: 10/10 polls returned the Tsukuba card IDm and PMm. The polling
   request, CRC, field-on wait, and parsing are in the application and
   `pm5-felica`; the system has a generic ISO18092 transport.
9. Add FeliCa read/write commands.
10. Add ISO14443A/B and ISO 7816-4 APDUs after FeliCa parity.
11. Continue moving C shim logic into Rust: the USB ring buffer and interrupt
    handling. The USB descriptors, OTG pin setup, FPGA loader, board pin
    setup, SPI init, SSC transport, DMA/TMR setup, and target transport are
    already Rust. The Gowin vendor JTAG bit-banger and the SPL C glue remain.
12. Delete `reference/oldfirmware/` only after the Rust firmware has been
    stable on the real PM5.
