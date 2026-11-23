# felicity-of-proxmark5

PM5-only minimal FeliCa / NFC-B reader. Proxmark5 最高の瞬間.

## Scope

- Proxmark5 (AT32F435) only.
- FeliCa at 212 kbps.
- ISO14443B and ISO 7816-4 APDU, for cards such as My Number Card.
- No Proxmark3 compatibility, LF, iCLASS, Legic, ISO15693, BWM, or CEP in the
  first version.

## Layout

```text
firmware/                  PM5-only application firmware
host/                      Go host CLI, proxy, and protocol tests
docs/protocol.md           host <-> PM5 frame format
docs/rc-s380.md            RC-S380 diagnostic reader notes
docs/for-ai-agents/        instructions for AI agents
reference/upstream-proxmark3  pinned upstream source for reference
reference/felica-rs        pinned RC-S380 / FeliCa Rust reference
tools/rcs380/              RC-S380 diagnostic CLI (Rust, crates.io felica)
```

## Current status

The host side has `pm5ctl`, `pm5flash`, and `pm5proxy`. `pm5ctl` supports the
in-memory fake device and `tcp://`; `pm5flash` writes a raw image through the
PM5 bootrom; `pm5proxy` bridges a serial port to TCP.

The firmware implements USB CDC, `PING`, `GET_INFO`, `FPGA_INFO`, an SSC
link test, and a command that reboots into the bootrom. The FPGA bitstream is
embedded and loaded over JTAG. FeliCa and ISO14443B are the next milestones.
It builds to a raw image at `firmware/build/firmware.bin`; see
`firmware/README.md`.

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping

cd ../firmware
make
make test
```

Once the firmware is flashed and the proxy is running:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
```
