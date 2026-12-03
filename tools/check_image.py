#!/usr/bin/env python3
"""Sanity-check a PM5 raw application image before flashing."""

import struct
import sys

FLASH_START = 0x08004000
# Last 128 KiB is reserved for the persistent profile storage block.
FLASH_END = 0x080E0000
RAM_START = 0x20000000
RAM_END = 0x20080000


def fail(message: str) -> None:
    print(f"check_image: {message}", file=sys.stderr)
    raise SystemExit(1)


def main() -> None:
    if len(sys.argv) != 2:
        fail("usage: check_image.py IMAGE.bin")

    data = open(sys.argv[1], "rb").read()
    if len(data) < 8:
        fail("image is shorter than the vector table")
    if len(data) > FLASH_END - FLASH_START:
        fail(f"image is too large: {len(data)} bytes")

    sp, reset = struct.unpack_from("<II", data, 0)
    if not (RAM_START <= sp <= RAM_END) or sp % 8 != 0:
        fail(f"initial stack pointer is not usable: 0x{sp:08x}")

    reset_addr = reset & ~1
    if reset & 1 == 0:
        fail("reset vector does not have the Thumb bit set")
    if not (FLASH_START <= reset_addr < FLASH_END):
        fail(f"reset vector points outside the application: 0x{reset:08x}")
    if len(data) < reset_addr - FLASH_START + 4:
        fail("reset vector points past the end of the image")

    print(
        f"check_image: ok: {len(data)} bytes, "
        f"sp=0x{sp:08x}, reset=0x{reset_addr:08x}"
    )


if __name__ == "__main__":
    main()
