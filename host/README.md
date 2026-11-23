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

`pm5flash` writes a raw fullimage through the PM5 bootrom, using the bootrom's
OLD frames. It does not use the PM3 client.

```bash
go run ./cmd/pm5flash -port tcp://127.0.0.1:4000 -image /path/fullimage.bin
```

The default destination is `0x08004000`; the default permitted end is
`0x08100000`. The image is padded to the 2048-byte flash unit with `0xFF`.

## Layout

```text
cmd/pm5ctl/          runtime CLI entry point
cmd/pm5flash/        bootrom flasher
cmd/proxy/           serial <-> TCP byte bridge
internal/protocol/   runtime frame encoding, CRC, command IDs
internal/flash/      bootrom OLD-frame flasher
internal/transport/  byte transport interface, fake device, TCP
internal/device/     PM5 runtime command methods
```
