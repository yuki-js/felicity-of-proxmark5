# Old C firmware

> This is the C reference firmware. It is read-only. Do not build, flash,
> or run it. New development is in `../../firmware/` (Rust).

PM5-only firmware. The first milestone is deliberately small:

- 288 MHz core clock from the PM5 8 MHz crystal
- USB CDC ACM device
- `PING` and `GET_INFO` over the frame format in
  `docs/for-ai-agents/protocol.md`

The FPGA bitstream is embedded in the image. `FPGA_INFO` loads it on first
use and reads the Gowin IDCODE, USERCODE, and status over JTAG.
`FELICA_POLL` sends a 212 kbps Polling request and returns IDm/PMm plus the
parser state and a raw SSC sample for diagnosis. ISO14443B is not
implemented yet.

Verified on the real PM5:

```text
idcode=0x1100381b usercode=0x00004e9b status=0x0001f020
```

`ssc-test felica` configures the FPGA for ISO18092 listening, turns the field
on briefly, and captures bytes from SPI4/DMA. `ssc-test sniff` captures the
HF sniffer stream instead. `ssc-test probe` captures the ISO18092 envelope
probe (min/max per 8 bit periods). A non-zero `captured` count means the SSC
link is running.

## Historical build notes (do not run)

These commands are kept for reference only. Do not build this firmware.

The build uses the pinned AT32 HAL under
`../upstream-proxmark3/armlib`. It compiles those vendor files
directly and does not run `make` inside the reference submodule.

```bash
cd reference/oldfirmware
make
make test
```

Output:

- `build/firmware.elf`
- `build/firmware.bin` — raw image linked for `0x08004000`

`make test` builds `src/protocol.c` for the host and checks `PING`, `GET_INFO`,
byte-by-byte framing, CRC rejection, and resynchronisation.

## Historical flash notes (do not run)

These steps are kept for reference only. Do not flash or run this firmware.

The bootrom stays at `0x08000000-0x08003fff`. The application is linked at
`0x08004000`. `pm5flash` writes the raw image through the bootrom's OLD
frames.

1. For the first write, put the PM5 into boot mode (hold the button while
   resetting/powering on).
2. Start the proxy on the machine that sees `/dev/ttyACM0`:

   ```bash
   ./pm5proxy -serial /dev/ttyACM0 -listen 127.0.0.1:4000
   ```

3. Flash:

   ```bash
   ./pm5flash -port tcp://127.0.0.1:4000 -image reference/oldfirmware/build/firmware.bin
   ```

`pm5flash` sends `CMD_HARDWARE_RESET` at the end and the application starts.

After that, the running application can enter the bootrom by itself:

```bash
./pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
./pm5flash -port tcp://127.0.0.1:4000 -image reference/oldfirmware/build/firmware.bin
```

The device re-enumerates after each reset. `pm5proxy` opens the serial port
for each client, so it does not need to be restarted. On dejima, the new
`/dev/ttyACM0` node may be `root:dialout 0660`; see
`docs/for-ai-agents/dejima-access.md` if the proxy reports `Permission
denied`.

Test the application:

```bash
./pm5ctl -port tcp://127.0.0.1:4000 ping
./pm5ctl -port tcp://127.0.0.1:4000 info
```

LED A turns on when the USB device is configured.

## Recovery

Keep a full-flash backup before the first write. If the custom image does not
enumerate, use the bootrom/DFU recovery path. Do not write below
`0x08004000`: that range contains the bootrom.

The output length is about 11 KiB and is padded by `pm5flash` to a 2048-byte
flash unit with `0xFF`.
