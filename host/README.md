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

`-port` is reserved for the serial transport and is not implemented yet. With
no `-port`, the CLI uses the in-memory fake device.

## Docker

Docker is optional, but it keeps the Go version pinned without installing Go on
the host.

```bash
docker build -t pm5ctl host
docker run --rm pm5ctl ping
docker run --rm pm5ctl info
```

The fake device needs no USB device. For a real PM5 later, pass the serial
device through, for example `--device=/dev/ttyACM0`.

## Layout

```text
cmd/pm5ctl/          CLI entry point
internal/protocol/   frame encoding, CRC, command IDs
internal/transport/  byte transport interface and fake device
internal/device/     PM5 command methods
```
