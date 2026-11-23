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
host/                      Go host CLI and protocol tests
docs/protocol.md           host <-> PM5 frame format
reference/upstream-proxmark3  pinned upstream source for reference
```

## Current status

The host-side walking skeleton is in `host/`. It uses an in-memory fake PM5
that answers `PING` and `GET_INFO`; the USB serial transport and the firmware
are next.

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping
```
