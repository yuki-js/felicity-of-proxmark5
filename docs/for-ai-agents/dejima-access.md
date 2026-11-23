# Dejima access

The PM5 is attached to the `dejima` pod in the `aok` namespace. Use this
procedure only. `kubectl exec` and `kubectl cp` are forbidden. Use SSH and
`scp` for the proxy copy and start. If SSH is unavailable, stop and report; do
not fall back to `kubectl exec`.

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

Default action: stop and report. The permanent fix is to add `user` to
`dialout` in the dejima pod.

With explicit approval from the user, this diagnostic and fix are allowed:

```bash
kubectl -n aok exec <pod> -- lsusb
kubectl -n aok exec <pod> -- ls -l /dev/ttyACM0
kubectl -n aok exec <pod> -- id
kubectl -n aok exec <pod> -- tail -20 /tmp/pm5proxy.log
kubectl -n aok exec <pod> -- chmod 666 /dev/ttyACM0
```

The first four commands are read-only. `chmod` changes only the device node
mode. The node returns to `root:dialout 0660` when the PM5 re-enumerates, so
repeat the fix after a reset. Record that the user approved the exception.
Do not use `kubectl exec` for anything else.
