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

## Rust firmware verification

On 2026-11-24, the Rust firmware on the PM5 returned the same response 10
times out of 10 with the Tsukuba card on the HF antenna.

```text
status=0 state=5 len=22 crc=true
idm=01 13 03 00 e2 23 26 03
pmm=03 32 42 82 82 47 aa ff
```

The live raw SSC window from the pre-refactor `ssc-test poll` diagnostic was:

```text
f8 ff ff ff ff ff 6f 92 45 02 04 44 06 06
38 22 26 03 06 66 12 0a 0a 12 af fa 07 ca
0e 00 00 00
```

That 32-byte window is a regression test in `pm5-felica`. It covers a long
leading `0xff` run and a sync that is not byte-aligned to the start of the
captured buffer.
