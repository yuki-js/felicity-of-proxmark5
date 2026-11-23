# AGENTS.md

## Project scope

This repository is a PM5-only FeliCa / NFC-B project.

- Target: Proxmark5 (AT32F435) only.
- Protocols: FeliCa at 212 kbps and ISO14443B / ISO 7816-4 APDU.
- No Proxmark3 compatibility, no LF, no iCLASS, no Legic, no ISO15693.
- Do not use the upstream `pm3` client, PM3 NG commands, or PM3 hardware.
- `reference/upstream-proxmark3` is a read-only reference submodule.
- Host code is Go; firmware is C.

## What you must do

- Read this file before touching dejima.
- Use only the access procedure in this file.
- Start a dejima Job only when no dejima pod is running.
- Build `pm5proxy` from `host/cmd/proxy` as a static Linux binary.
- Copy only that binary to `/tmp/pm5proxy` in the dejima pod.
- Start only `pm5proxy` with `/dev/ttyACM0` and the TCP port. The `chmod` of
  the copied binary is part of starting it.
- Stop and report if `cmd/proxy` is missing, the build fails, the pod is not
  ready, the proxy does not start, or `pm5ctl` cannot reach the port.
- Delete your temporary kubeconfigs after `pm5ctl` has reached the proxy.
- Keep the project PM5-only and PM3-free.

## What you must not do

- Do not use PM3 hardware, PM3 NG commands, or the upstream `pm3` client.
- Do not run commands in dejima other than copying and starting `pm5proxy`.
- Do not browse files, read logs, install packages, read `/dev/ttyACM0`
  directly, or change configuration in dejima.
- Do not delete the dejima Job or Pod. The user handles cleanup.
- Do not substitute `socat`, `ser2net`, or another proxy for `pm5proxy`.
- Do not expose the proxy through an Ingress or a public address.
- Do not print or commit tokens or kubeconfigs.
- Do not modify `reference/upstream-proxmark3`.
- Do not add LF, iCLASS, Legic, ISO15693, or PM3 compatibility.

## Dejima policy

The PM5 is attached to the `dejima` pod in the `aok` namespace. Against
dejima, the agent may perform **only** these operations:

1. Start a dejima Job when no dejima pod is running.
2. Copy the `pm5proxy` binary into the dejima pod.
3. Start `pm5proxy` and open its TCP port.

Everything else on dejima is forbidden. Do not use `kubectl exec` for shell
exploration, package installation, file browsing, reading logs, running `pm3`,
reading `/dev/ttyACM0` directly, or changing configuration. Do not delete the
Job or Pod. If the proxy fails, report the error to the user and stop. The user
owns cleanup.

This restriction applies to the dejima pod. It does not restrict work in this
repository.

The proxy is a dumb byte bridge between `/dev/ttyACM0` and TCP. It must not
parse PM3/PM5 frames or implement card logic.

## Dejima access from devpod

Use a temporary kubeconfig. Do not print tokens and do not commit them.

```bash
TOKEN=$(cat /var/run/secrets/kubernetes.io/serviceaccount/token)
cat > /tmp/opencode/devpod-kubeconfig <<EOF
apiVersion: v1
kind: Config
clusters:
- name: local
  cluster:
    server: https://10.96.0.1:443
    insecure-skip-tls-verify: true
contexts:
- name: local
  context:
    cluster: local
    user: sa
current-context: local
users:
- name: sa
  user:
    token: ${TOKEN}
EOF
chmod 600 /tmp/opencode/devpod-kubeconfig
unset TOKEN

ADMIN_TOKEN=$(KUBECONFIG=/tmp/opencode/devpod-kubeconfig kubectl -n devpod create token devpod-admin)
cat > /tmp/opencode/admin-kubeconfig <<EOF
apiVersion: v1
kind: Config
clusters:
- name: local
  cluster:
    server: https://10.96.0.1:443
    insecure-skip-tls-verify: true
contexts:
- name: local
  context:
    cluster: local
    user: admin
current-context: local
users:
- name: admin
  user:
    token: ${ADMIN_TOKEN}
EOF
chmod 600 /tmp/opencode/admin-kubeconfig
unset ADMIN_TOKEN

KUBECONFIG=/tmp/opencode/admin-kubeconfig kubectl auth can-i create jobs -n aok
```

### Start dejima if needed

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

### Build and copy the proxy

`cmd/proxy` is the Go proxy. Build a static Linux binary:

```bash
cd host
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
  go build -trimpath -o /tmp/opencode/pm5proxy ./cmd/proxy
```

If `cmd/proxy` does not exist, stop and report. Do not substitute `socat`,
`ser2net`, or `pm3`.

```bash
POD=$(KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok get pods -l app=aok-dejima \
  -o jsonpath='{.items[0].metadata.name}')

KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok cp /tmp/opencode/pm5proxy "$POD:/tmp/pm5proxy"
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok exec "$POD" -- chmod +x /tmp/pm5proxy
```

### Start the proxy

```bash
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok exec "$POD" -- sh -c \
  'nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:4000 >/tmp/pm5proxy.log 2>&1 &'
```

Get the pod IP:

```bash
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok get pod "$POD" -o jsonpath='{.status.podIP}'
```

From devpod:

```bash
pm5ctl -port tcp://<pod-ip>:4000 ping
```

If direct pod IP access is blocked, use a local port-forward. This is a
devpod-side operation, not a dejima operation:

```bash
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok port-forward "$POD" 4000:4000
pm5ctl -port tcp://127.0.0.1:4000 ping
```

Do not expose the proxy through an Ingress or a public address. Bind it only
inside the cluster.

### Cleanup of temporary credentials

After `pm5ctl` has reached the proxy successfully, the agent may delete its own
temporary kubeconfigs:

```bash
rm -f /tmp/opencode/devpod-kubeconfig /tmp/opencode/admin-kubeconfig
```

Leave the dejima Job and Pod running. The user handles their cleanup.

## If context is lost

Read this file before touching dejima. Do not guess the access method and do
not improvise a different proxy. If `pm5proxy` or `cmd/proxy` is missing, stop
and ask the user.
