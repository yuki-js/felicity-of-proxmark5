# Host tool

`pm5ctl` is the host-side CLI. The first milestone is a fake device that
answers `PING` and `GET_INFO`; USB serial comes after the protocol is stable.

## Build and test

```bash
cd host
go test ./...
go run ./cmd/pm5ctl ping
go run ./cmd/pm5ctl info
```

With no `-port`, the CLI uses the in-memory fake device. To use a PM5 behind
`pm5proxy`:

```bash
go run ./cmd/proxy -serial /dev/ttyACM0 -listen 127.0.0.1:4000
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
```

`pm5proxy` is a byte bridge between the serial port and TCP. It serves one
client at a time and does not parse PM3/PM5 frames.

## Layout

```text
cmd/pm5ctl/          CLI entry point
cmd/proxy/           serial <-> TCP byte bridge
internal/protocol/   frame encoding, CRC, command IDs
internal/transport/  byte transport interface, fake device, TCP
internal/device/     PM5 command methods
```
