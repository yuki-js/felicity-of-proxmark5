# Dejima access

The PM5 is attached to the `dejima` pod in the `aok` namespace. Use this
procedure only. Do not improvise another proxy or run other commands in dejima.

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

## 3. Build, copy, and start the proxy

```bash
cd host
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
  go build -trimpath -o /tmp/opencode/pm5proxy ./cmd/proxy

POD=$(KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok get pods -l app=aok-dejima \
  -o jsonpath='{.items[0].metadata.name}')

KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok cp /tmp/opencode/pm5proxy "$POD:/tmp/pm5proxy"
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok exec "$POD" -- chmod +x /tmp/pm5proxy
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok exec "$POD" -- sh -c \
  'nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:4000 >/tmp/pm5proxy.log 2>&1 &'
```

## 4. Connect

```bash
POD_IP=$(KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok get pod "$POD" -o jsonpath='{.status.podIP}')

pm5ctl -port tcp://$POD_IP:4000 ping
```

If direct pod IP access is blocked, use a devpod-side port-forward:

```bash
KUBECONFIG=/tmp/opencode/admin-kubeconfig \
  kubectl -n aok port-forward "$POD" 4000:4000
pm5ctl -port tcp://127.0.0.1:4000 ping
```

## 5. Cleanup credentials

After `pm5ctl` reaches the proxy:

```bash
rm -f /tmp/opencode/devpod-kubeconfig /tmp/opencode/admin-kubeconfig
```

Leave the Job and Pod running. The user handles cleanup.
