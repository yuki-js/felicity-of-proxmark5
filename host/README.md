# Host tool

`pm5ctl` is the host-side CLI. It supports the in-memory fake device and a
PM5 behind `pm5proxy`.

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
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 fpga-info
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 felica-emulate 2
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 pwm 0x400
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test felica
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test sniff
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ssc-test probe
```

`reboot-bootloader` asks the running PM5 application to reset into the
bootrom. The device re-enumerates, so the current connection closes.

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
go run ./cmd/pm5flash -port tcp://127.0.0.1:4000 -image /path/to/firmware.bin
```

The Rust firmware lives in `../firmware/`. It does not implement USB yet. The
C firmware in `../reference/oldfirmware/` is a read-only reference; do not rebuild it.

## Dejima bring-up

`scripts/dejima.sh` follows `docs/for-ai-agents/dejima-access.md`. It creates
the temporary kubeconfigs, starts a dejima Job only when no pod is running,
builds the host tools, copies only `pm5proxy` with `scp`, starts it with SSH,
opens the local SSH forward, and removes the temporary kubeconfigs after
`pm5ctl` reaches the proxy. It never uses `kubectl exec` or `kubectl cp`.

```bash
./host/scripts/dejima.sh up
./host/scripts/dejima.sh flash firmware/target/thumbv7em-none-eabi/release/felicity-pm5.bin
./host/scripts/dejima.sh rcs380 poll 10
./host/scripts/dejima.sh status
```

`up` is idempotent. `flash` restarts the proxy after each USB
re-enumeration. `rcs380` builds the tool with Cargo, copies it with `scp`, and
starts it with SSH. The script needs `kubectl`, `ssh`, `scp`, and `go`; the
RC-S380 subcommand also needs `cargo`.

`pm5proxy` is a byte bridge between the serial port and TCP. It serves one
client at a time, opens the serial port for each client, and does not parse
PM3/PM5 frames.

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
