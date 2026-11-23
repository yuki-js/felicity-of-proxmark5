# Firmware

PM5-only firmware. The first milestone is deliberately small:

- 288 MHz core clock from the PM5 8 MHz crystal
- USB CDC ACM device
- `PING` and `GET_INFO` over the frame format in `docs/protocol.md`

It does not touch the FPGA, the RF front end, FeliCa, or ISO14443B yet.

## Build

The build uses the pinned AT32 HAL under
`reference/upstream-proxmark3/armlib`. It compiles those vendor files
directly and does not run `make` inside the reference submodule.

```bash
cd firmware
make
make test
```

Output:

- `build/firmware.elf`
- `build/firmware.bin` — raw image linked for `0x08004000`

`make test` builds `src/protocol.c` for the host and checks `PING`, `GET_INFO`,
byte-by-byte framing, CRC rejection, and resynchronisation.

## Flash

The bootrom stays at `0x08000000-0x08003fff`. The application is linked at
`0x08004000`. `pm5flash` writes the raw image through the bootrom's OLD
frames.

1. Put the PM5 into boot mode (hold the button while resetting/powering on).
2. Start the proxy on the machine that sees `/dev/ttyACM0`:

   ```bash
   ./pm5proxy -serial /dev/ttyACM0 -listen 127.0.0.1:4000
   ```

3. Flash:

   ```bash
   ./pm5flash -port tcp://127.0.0.1:4000 -image firmware/build/firmware.bin
   ```

`pm5flash` sends `CMD_HARDWARE_RESET` at the end. The proxy's serial handle
becomes stale when the device re-enumerates; restart `pm5proxy`, then test:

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
