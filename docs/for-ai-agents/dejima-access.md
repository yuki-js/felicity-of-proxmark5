# Dejima access

The PM5 and the two RC-S380 readers are USB devices attached to the
`granite` node. They are reached through the `dejima` pod in the `aok`
namespace.

## What dejima is

`dejima` is a work-environment definition in the `aok` namespace, held as a
CronJob. A Job is created from that definition only when it is needed, and
the Job starts a Pod with the label `app=aok-dejima`. The Pod runs privileged
so that it can reach the host's USB paths, and it is fixed to the `granite`
node.

The Pod is disposable. It stops after a set time and is then deleted. The
time limit comes from `aok-hermes-k8s/manifests/dejima.yaml`. Anything written
inside the Pod disappears with it. The PM5 and the RC-S380 readers are
physical devices outside the Pod; only their USB nodes are visible from it.

From devpod there is no kubeconfig at the start. `prepare.sh` makes a
temporary kubeconfig, creates the Job if no dejima Pod is running, and waits
for SSH. The kubeconfig stays in place for reuse. SSH reaches
`Service/dejima` on port 22.

## Where actions happen

Actions fall into two places. Inside dejima the rule is a blacklist: anything
not listed under "On dejima" is allowed. On devpod, `AGENTS.md` and "On
devpod" below apply.

The scripts in `host/scripts/` exist so the same commands do not have to be
entered each time.

## On dejima

Commands inside dejima are allowed unless they appear in the prohibitions
below. If SSH is unavailable, stop and report; do not fall back to
`kubectl exec`.
SSH が通らないことは、pod が存在しないことを意味しない。トンネル切れ、sshd 側の問題、経路の問題でも SSH は通らない。SSH が通らないときは、先に pod が Running で存在するかを確認してから原因を切り分ける。

### Prohibitions

This is a blacklist. Everything not listed here is allowed inside dejima.

- `kubectl exec` and `kubectl cp` are forbidden, without exception.
- Do not call `ssh` or `scp` directly. Use the scripts listed above.

Browsing files, reading logs, installing packages, changing configuration
inside the Pod, and running FeliCa commands against either RC-S380 are
therefore allowed. Those changes disappear when the Pod is deleted.

## On devpod (this environment)

- Build host tools with `deploy-tools.sh`, or with `cargo` and `go build` in
  the repository. The `reference/` directories are for reading; copy one to a
  work directory before building or running it.
- Run `pm5ctl` against the local forward at `127.0.0.1:4000`.
- Let `prepare.sh` create the temporary kubeconfigs. They stay in place for
  reuse.
- Keep the SSH tunnel to the proxy on port 4000. Use `reconnect.sh` after PM5
  re-enumeration.
- Call dejima only through `dssh.sh` and `dscp.sh`. Do not call `ssh`, `scp`,
  or `kubectl exec` / `kubectl cp` directly.
- Repository work on devpod follows `AGENTS.md`: this is a full-scratch PM5
  implementation independent of PM3, references are for reading, and a crate
  should be used when it fits instead of being forced to fit.

## 1. Prepare dejima

Run only when dejima is not ready:

```bash
./host/scripts/prepare.sh
```

`prepare.sh` creates temporary kubeconfigs, starts a dejima Job only when no
dejima pod is running, and waits for SSH. The kubeconfigs stay in place for
reuse. Do not reimplement these steps by hand.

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

Use `host/scripts/dssh.sh` for commands inside dejima:

```bash
./host/scripts/dssh.sh '<command>'
```

Do not call `ssh` directly. Use `host/scripts/dscp.sh` for file copies when a
script does not already cover them.

## 3. Connect

After `prepare.sh` finishes, `pm5ctl` can reach the proxy through the local
forward:

```bash
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 ping
```

## 4. Keep the environment

The temporary kubeconfigs stay in place after `prepare.sh` finishes; they are
used more than once. The Job and Pod stay running because they were started
for this work. The user decides when to remove them.

## 5. USB device node permission denied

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
and card emulator. Use it for the PM5 FeliCa path and for reading cards placed
on the readers.

`deploy-tools.sh` builds `tools/rcs380` on devpod and copies it to
`/tmp/rcs380`. Do not copy or start it by hand.

Start the emulator through `dssh.sh`:

```bash
./host/scripts/dssh.sh 'chmod +x /tmp/rcs380; nohup /tmp/rcs380 emulate >/tmp/rcs380.log 2>&1 < /dev/null &'
```

Read the RC-S380 status and log through `dssh.sh`:

```bash
./host/scripts/dssh.sh 'lsusb | grep -i 054c'
./host/scripts/dssh.sh 'tail -20 /tmp/rcs380.log'
```

Two RC-S380 readers are attached. `rcs380` opens the first matching reader
unless one is selected. Pass `--usb <bus:addr>`, for example `--usb 001:018`,
or set `RCS380_USB` to choose a reader. The bus and device address come from
`lsusb`, and the USB node is `/dev/bus/usb/<bus>/<dev>`.

Run FeliCa commands through `dssh.sh`. Use `--usb` when both readers are
attached:

```bash
./host/scripts/dssh.sh '/tmp/rcs380 --usb 001:018 poll'
./host/scripts/dssh.sh '/tmp/rcs380 --usb 001:018 read'
./host/scripts/dssh.sh '/tmp/rcs380 --usb 001:018 dump'
```

The emulator is configured with system `0x0123`, IDm
`0123456789abcdef`, and PMm `0001ffffffffffff`. The expected results for a
PM5 poll against the emulator are:

- RC-S380 log: `polling request: system=0xFFFF request=0x00`
- PM5: `status=0`, `crc=true`, `idm=01 23 45 67 89 ab cd ef`,
  `pmm=00 01 ff ff ff ff ff ff`

Run the PM5 poll from devpod:

```bash
/tmp/opencode/pm5ctl -port tcp://127.0.0.1:4000 felica-poll
```

If an RC-S380 fails to open its USB device, check the node through `dssh.sh`:

```bash
./host/scripts/dssh.sh 'ls -l /dev/bus/usb/<bus>/<dev>'
./host/scripts/dssh.sh 'id'
```

If the SSH user cannot open the node because of permissions, apply the
device-node `chmod` described in section 5 and retry the command. If the SSH
user does not have passwordless sudo, stop and report.

Stop the emulator through `dssh.sh` when the test is done:

```bash
./host/scripts/dssh.sh 'pkill -f /tmp/rcs380'
```

## 7. Flash the PM5 firmware

`pm5flash` runs on devpod and reaches the PM5 through the proxy. Do not copy
it to dejima, and do not use `kubectl exec` or `kubectl cp`.

Build the image before writing:

```bash
cd firmware
make build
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

`pm5flash` writes from `0x08004000` and resets the device at the end; it
does not write the bootrom below that address. If the new image does not
enumerate, hold the button while powering on to enter the bootrom and flash
again. The source is kept in Git, so a previously working image can be
rebuilt; no known-good binary has to be saved first.
