# Dejima access

The PM5 and the RC-S380 are attached to the `dejima` pod in the `aok`
namespace. Use this procedure only. `kubectl exec` and `kubectl cp` are
forbidden, without exception. Direct `ssh` and `scp` calls are also
forbidden. Use `host/scripts/prepare.sh`, `host/scripts/dssh.sh`,
`host/scripts/dscp.sh`, and `host/scripts/flash.sh`. If SSH is unavailable, stop and report; do not fall
back to `kubectl exec`.

## 1. Prepare dejima

Run only when dejima is not ready:

```bash
./host/scripts/prepare.sh
```

`prepare.sh` creates temporary kubeconfigs, starts a dejima Job only when no
dejima pod is running, waits for SSH, then deletes the temporary kubeconfigs.
Do not reimplement these steps by hand.

SSH が通らないことは、pod が存在しないことを意味しない。トンネル切れ、sshd 側の問題、経路の問題でも SSH は通らない。SSH が通らないときは、先に pod が Running で存在するかを確認してから原因を切り分ける。

If the host tools are missing or need updating, run:

```bash
./host/scripts/deploy-tools.sh
```

`deploy-tools.sh` builds the tools on devpod and copies `rcs380` and
`pm5proxy` to dejima through the script's internal `scp`.

After PM5 re-enumeration (bootrom reboot, flash reset, power cycle), do not
run `prepare.sh`. Run:

```bash
./host/scripts/reconnect.sh app
```

`reconnect.sh` fixes `/dev/ttyACM0` permission, restarts `pm5proxy`, and
restores the local tunnel. Use `./host/scripts/reconnect.sh tcp` while the PM5
is in bootrom and the app protocol is not expected to answer yet.

## 2. SSH commands

Use `host/scripts/dssh.sh` for SSH commands that this document allows:

```bash
./host/scripts/dssh.sh '<allowed-command>'
```

Do not call `ssh` directly. Do not use `dssh.sh` for shell exploration, log
reading outside the allowed cases, package installation, reading
`/dev/ttyACM0`, changing configuration, or deleting the Job/Pod.

## 3. Connect

After `prepare.sh` finishes, `pm5ctl` can reach the proxy through the local
forward:

```bash
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 ping
```

## 4. Cleanup credentials

`prepare.sh` deletes the temporary kubeconfigs after `pm5ctl` reaches the
proxy. Leave the Job and Pod running. The user handles cleanup.

## 5. Known failure: USB device node permission denied

If the SSH user cannot open a USB device node because of permissions, use
`dssh.sh` to run `sudo -n chmod 666` on that device node. This `chmod` is
permanently allowed for PM5 and RC-S380 USB device nodes. Never use
`kubectl exec` or `kubectl cp` for this.

### PM5 `/dev/ttyACM0`

If `lsusb` shows the PM5 and `/dev/ttyACM0` exists, but `pm5proxy` logs
`open /dev/ttyACM0: Permission denied`, the SSH user cannot open the device
node. The usual cause is that `/dev/ttyACM0` is `root:dialout` with mode
`0660` and the SSH user `user` is not in `dialout`.

`prepare.sh` and `reconnect.sh` apply `sudo -n chmod 666 /dev/ttyACM0` before
starting the proxy. After PM5 re-enumeration, run:

```bash
./host/scripts/reconnect.sh app
```

If you need to confirm the state before retrying, use `dssh.sh` for the
read-only check:

```bash
./host/scripts/dssh.sh 'lsusb; ls -l /dev/ttyACM0; id; tail -20 /tmp/pm5proxy.log'
```

The node returns to `root:dialout 0660` when the PM5 re-enumerates, so repeat
the fix after a reset by running `reconnect.sh`.

### RC-S380 `/dev/bus/usb/<bus>/<dev>`

If `rcs380` fails with `PermissionDenied` when opening an RC-S380, check the
USB node:

```bash
./host/scripts/dssh.sh 'lsusb | grep -i 054c; ls -l /dev/bus/usb/<bus>/<dev>; id'
```

Apply the fix through `dssh.sh`, then retry the `rcs380` command:

```bash
./host/scripts/dssh.sh 'sudo -n chmod 666 /dev/bus/usb/<bus>/<dev>'
```

If the SSH user does not have passwordless sudo, stop and report; the
permanent fix is to give the SSH user access to the device node in the dejima
pod.

## 6. RC-S380 FeliCa diagnostics

The RC-S380 is on the same node as the PM5. It is a reference FeliCa reader
and card emulator. Use it only for the PM5 FeliCa path: verifying that the
PM5 transmits a poll, that the SSC path receives the reply, and that
`pm5-felica` parses it.

`prepare.sh` builds `tools/rcs380` on devpod and copies it to `/tmp/rcs380`.
Do not copy or start it by hand.

Start the emulator through `dssh.sh`:

```bash
./host/scripts/dssh.sh 'chmod +x /tmp/rcs380; nohup /tmp/rcs380 emulate >/tmp/rcs380.log 2>&1 < /dev/null &'
```

Read the RC-S380 status and log through `dssh.sh`. These are the only
additional SSH commands allowed:

```bash
./host/scripts/dssh.sh 'lsusb | grep -i 054c'
./host/scripts/dssh.sh 'tail -20 /tmp/rcs380.log'
```

Run the PM5 poll from devpod:

```bash
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
```

The emulator is configured with system `0x0123`, IDm
`0123456789abcdef`, and PMm `0001ffffffffffff`. The expected results are:

- RC-S380 log: `polling request: system=0xFFFF request=0x00`
- PM5: `status=0`, `crc=true`, `idm=01 23 45 67 89 ab cd ef`,
  `pmm=00 01 ff ff ff ff ff ff`

If the RC-S380 fails to open its USB device, check the node through `dssh.sh`:

```bash
./host/scripts/dssh.sh 'ls -l /dev/bus/usb/<bus>/<dev>'
./host/scripts/dssh.sh 'id'
```

If the SSH user cannot open the node because of permissions, apply the
device-node `chmod` described in section 5 and retry the command. If the SSH
user does not have passwordless sudo, stop and report. Do not use
`kubectl exec` or `kubectl cp` for the RC-S380.

Stop the emulator through `dssh.sh` when the test is done:

```bash
./host/scripts/dssh.sh 'pkill -f /tmp/rcs380'
```

Do not use `dssh.sh` for package installation, shell exploration, or any
other command.

## 7. Flash the PM5 firmware

`pm5flash` runs on devpod and reaches the PM5 through the proxy. Do not copy
it to dejima, and do not use `kubectl exec` or `kubectl cp`.

Build the image and keep the last known-good image before writing:

```bash
cd firmware
make build
TARGET_DIR=$(python3 -c "import tomllib,pathlib; p=pathlib.Path('.cargo/config.toml'); print((tomllib.loads(p.read_text()).get('build',{}).get('target-dir','target')) if p.exists() else 'target')")
cp "$TARGET_DIR/thumbv7em-none-eabi/release/felicity-pm5.bin" \
  /tmp/opencode/felicity-pm5-known-good.bin
```

Then run:

```bash
./host/scripts/flash.sh
```

When an image path is given, `flash.sh` uses it. When no path is given, it
resolves the target directory from `firmware/.cargo/config.toml`
(`build.target-dir`) and uses the release image in that directory.

`flash.sh` uses `prepare.sh` for the initial bring-up, then uses
`reconnect.sh` after bootrom re-enumeration and after the flash reset. It runs
`pm5flash` on devpod through the proxy and verifies the application. Do not
flash by hand.

`pm5flash` writes from `0x08004000` and resets the device at the end. Never
write below `0x08004000`; that range is the bootrom.

If the new image does not enumerate, power the PM5 on with the button held to
enter the bootrom, then flash `/tmp/opencode/felicity-pm5-known-good.bin`.
