# FeliCa poll capture

Real card: University of Tsukuba student card (FeliCa Standard).
Captured from the C firmware over the PM5.

Decoded polling response (22 bytes):

```text
b2 4d 12 01 01 13 03 00 e2 23 26 03 03 32 42 82 82 47 aa ff 02 9b
```

- IDm: `01 13 03 00 e2 23 26 03`
- PMm: `03 32 42 82 82 47 aa ff`

Poll request for system code `0xFFFF`:

```text
b2 4d 06 00 ff ff 00 00 09 21
```

The FPGA emits the demodulated stream with each byte's bit order reversed.
The parser starts at the first non-zero byte; the sync can be found at a bit
offset inside a byte. For host tests, reverse each byte's bits to build the
raw stream and append at least one trailing byte. The C parser reads one byte
past the CRC before it declares the frame complete.
