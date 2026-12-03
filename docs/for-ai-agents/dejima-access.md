# Dejima access

The PM5 and the RC-S380 are attached to the `dejima` pod in the `aok`
namespace. Use this procedure only. `kubectl exec` and `kubectl cp` are
forbidden, without exception. Use SSH and `scp` for copying, starting the
proxy and the RC-S380, and checking their logs and device permissions. If SSH
is unavailable, stop and report; do not fall back to `kubectl exec`.

## 1. Temporary kubeconfig

Do not print or commit tokens.

```bash
TOKEN=$(cat /var/run/secrets/kubernetes.io/serviceaccount/token)
KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl config set-cluster local \
  --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true
KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl config set-credentials sa --token="$TOKEN"
KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl config set-context local --cluster=local --user=sa
KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl config use-context local
unset TOKEN
chmod 600 /tmp/opencode/devpod-kubeconfig

ADMIN_TOKEN=$(KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl -n devpod create token devpod-admin)
KUBECONFIG=/tmp/opencode/admin-kubeconfig kubectl config set-cluster local \
  --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true
KUBECONFIG=/tmp/opencode/admin-kubeconfig kubectl config set-credentials admin --token="$ADMIN_TOKEN"
KUBECONFIG=/tmp/opencode/admin-kubeconfig kubectl config set-context local --cluster=local --user=admin
KUBECONFIG=/tmp/opencode/admin-kubeconfig kubectl config use-context local
unset ADMIN_TOKEN
chmod 600 /tmp/opencode/admin-kubeconfig
```

## 2. Start dejima if needed

```bash
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok get pods -l app=aok-dejima -o wide
```

If no pod is running:

```bash
JOB=dejima-manual-$(date +%s)
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok create job --from=cronjob/dejima "$JOB"
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok wait --for=condition=Ready pod -l job-name="$JOB" --timeout=180s
```

## 3. Build the proxy

```bash
cd host
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
  go build -trimpath -o /tmp/opencode/pm5proxy ./cmd/proxy
```

## 4. Copy and start via SSH

The SSH target is `user@dejima.aok.svc.cluster.local` on port 22. If SSH is
blocked by NetworkPolicy or no key is configured, stop and report.

```bash
scp -P 22 /tmp/opencode/pm5proxy \
  user@dejima.aok.svc.cluster.local:/tmp/pm5proxy

ssh -p 22 user@dejima.aok.svc.cluster.local \
  'chmod +x /tmp/pm5proxy; nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:4000 >/tmp/pm5proxy.log 2>&1 < /dev/null &'
```

Do not use the SSH session for shell exploration, log reading, package
installation, or any other command. It is only for copying and starting the
proxy.

If the proxy cannot open `/dev/ttyACM0`, see section 7. A `Permission
denied` error is a device-node permission problem, not a missing PM5.

## 5. Connect

Use an SSH local forward to reach the proxy from devpod:

```bash
ssh -N -p 22 -L 4000:127.0.0.1:4000 \
  user@dejima.aok.svc.cluster.local
pm5ctl -port tcp://127.0.0.1:4000 ping
```

The SSH forward is a devpod-side operation. Do not use it to run commands in
dejima.

## 6. Cleanup credentials

After `pm5ctl` reaches the proxy:

```bash
rm -f /tmp/opencode/devpod-kubeconfig /tmp/opencode/admin-kubeconfig
```

Leave the Job and Pod running. The user handles cleanup.

## 7. Known failure: `/dev/ttyACM0` permission denied

If `lsusb` shows the PM5 and `/dev/ttyACM0` exists, but `pm5proxy` logs
`open /dev/ttyACM0: Permission denied`, the SSH user cannot open the device
node. The usual cause is that `/dev/ttyACM0` is `root:dialout` with mode
`0660` and the SSH user `user` is not in `dialout`.

Use SSH for the read-only check:

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local \
  'lsusb; ls -l /dev/ttyACM0; id; tail -20 /tmp/pm5proxy.log'
```

The device-node `chmod` is permanently allowed. Run it and retry the proxy:

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local \
  'sudo -n chmod 666 /dev/ttyACM0'
```

`chmod` changes only the device node mode. The node returns to
`root:dialout 0660` when the PM5 re-enumerates, so repeat the fix after a
reset. Never use `kubectl exec` or `kubectl cp` for this. If the SSH user
does not have passwordless sudo, stop and report; the permanent fix is to add
`user` to `dialout` in the dejima pod.

## 8. RC-S380 FeliCa diagnostics

The RC-S380 is on the same node as the PM5. It is a reference FeliCa reader
and card emulator. Use it only for the PM5 FeliCa path: verifying that the
PM5 transmits a poll, that the SSC path receives the reply, and that
`pm5-felica` parses it.

Build the tool on devpod. It uses the published `felica` crate, not
`reference/felica-rs`:

```bash
cd tools/rcs380
cargo build --release
cp target/release/rcs380 /tmp/opencode/rcs380
```

Copy and start it via SSH:

```bash
scp -P 22 /tmp/opencode/rcs380 \
  user@dejima.aok.svc.cluster.local:/tmp/rcs380

ssh -p 22 user@dejima.aok.svc.cluster.local \
  'chmod +x /tmp/rcs380; nohup /tmp/rcs380 emulate >/tmp/rcs380.log 2>&1 < /dev/null &'
```

Read the RC-S380 status and log via SSH. These are the only additional SSH
commands allowed:

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local 'lsusb | grep -i 054c'
ssh -p 22 user@dejima.aok.svc.cluster.local 'tail -20 /tmp/rcs380.log'
```

Run the PM5 poll from devpod:

```bash
pm5ctl -port tcp://127.0.0.1:4000 felica-poll
```

The emulator is configured with system `0x0123`, IDm
`0123456789abcdef`, and PMm `0001ffffffffffff`. The expected results are:

- RC-S380 log: `polling request: system=0xFFFF request=0x00`
- PM5: `status=0`, `crc=true`, `idm=01 23 45 67 89 ab cd ef`,
  `pmm=00 01 ff ff ff ff ff ff`

If the RC-S380 fails to open its USB device, check the node via SSH:

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local 'ls -l /dev/bus/usb/<bus>/<dev>'
ssh -p 22 user@dejima.aok.svc.cluster.local 'id'
```

If the node is `root`-only and the SSH user cannot open it, stop and report.
Do not use `kubectl exec` or `kubectl cp` for the RC-S380.

Stop the emulator via SSH when the test is done:

```bash
ssh -p 22 user@dejima.aok.svc.cluster.local 'pkill -f /tmp/rcs380'
```

Do not use the SSH session for package installation, shell exploration, or
any other command.

## 9. Flash the PM5 firmware

`pm5flash` runs on devpod and reaches the PM5 through the proxy. Do not copy
it to dejima, and do not use `kubectl exec` or `kubectl cp`.

Build the image and keep the last known-good image before writing:

```bash
cd firmware
make build
cp target/thumbv7em-none-eabi/release/felicity-pm5.bin \
  /tmp/opencode/felicity-pm5-known-good.bin
```

With the proxy running (sections 3 to 5), ask the application to enter the
bootrom:

```bash
cd host
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 reboot-bootloader
```

The device re-enumerates as the bootrom (`9ac4:4b8f proxmark3`). The node is
recreated as `root:dialout 0660`, so apply the section 7 `chmod` again if the
proxy reports `Permission denied`. Then flash:

```bash
go run ./cmd/pm5flash -port tcp://127.0.0.1:4000 \
  -image ../firmware/target/thumbv7em-none-eabi/release/felicity-pm5.bin
```

`pm5flash` writes from `0x08004000` and resets the device at the end. Never
write below `0x08004000`; that range is the bootrom. After the reset, apply
the section 7 `chmod` again and verify the application:

```bash
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 ping
go run ./cmd/pm5ctl -port tcp://127.0.0.1:4000 info
```

If the new image does not enumerate, power the PM5 on with the button held to
enter the bootrom, then flash `/tmp/opencode/felicity-pm5-known-good.bin`.
