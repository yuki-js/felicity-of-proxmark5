#!/usr/bin/env bash
# Prepare dejima, build and copy the tools, start the PM5 proxy, and open the
# SSH forward.
#
# Follows AGENTS.md and docs/for-ai-agents/dejima-access.md:
# - no kubectl exec / kubectl cp
# - no arbitrary SSH commands
# - no package installation inside dejima
# - scp only /tmp/rcs380 and /tmp/pm5proxy
# - pm5flash and pm5ctl stay on devpod
# - no PM5 firmware write
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=${REPO:-$(cd -- "$SCRIPT_DIR/../.." && pwd)}
OPENCODE_DIR=${OPENCODE_DIR:-/tmp/opencode}

SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}
PROXY_PORT=${PM5_PROXY_PORT:-4000}
LOCAL_PORT=${PM5_LOCAL_PORT:-$PROXY_PORT}

DEVPOD_KC="$OPENCODE_DIR/devpod-kubeconfig"
ADMIN_KC="$OPENCODE_DIR/admin-kubeconfig"
TUNNEL_PID="$OPENCODE_DIR/dejima-tunnel.pid"

SCP_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -P "$SSH_PORT")
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -p "$SSH_PORT")

if [[ ! "$SSH_PORT" =~ ^[0-9]+$ ]]; then
  echo "SSH_PORT must be numeric" >&2
  exit 1
fi

mkdir -p "$OPENCODE_DIR"

cleanup() {
  rm -f "$DEVPOD_KC" "$ADMIN_KC"
}
trap cleanup EXIT

# docs/for-ai-agents/dejima-access.md section 1.
# Tokens are never printed and kubeconfigs are temporary.
TOKEN=$(cat /var/run/secrets/kubernetes.io/serviceaccount/token)
KUBECONFIG="$DEVPOD_KC" kubectl config set-cluster local \
  --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true >/dev/null
KUBECONFIG="$DEVPOD_KC" kubectl config set-credentials sa --token="$TOKEN" >/dev/null
KUBECONFIG="$DEVPOD_KC" kubectl config set-context local --cluster=local --user=sa >/dev/null
KUBECONFIG="$DEVPOD_KC" kubectl config use-context local >/dev/null
unset TOKEN
chmod 600 "$DEVPOD_KC"

ADMIN_TOKEN=$(KUBECONFIG="$DEVPOD_KC" kubectl -n devpod create token devpod-admin)
KUBECONFIG="$ADMIN_KC" kubectl config set-cluster local \
  --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true >/dev/null
KUBECONFIG="$ADMIN_KC" kubectl config set-credentials admin --token="$ADMIN_TOKEN" >/dev/null
KUBECONFIG="$ADMIN_KC" kubectl config set-context local --cluster=local --user=admin >/dev/null
KUBECONFIG="$ADMIN_KC" kubectl config use-context local >/dev/null
unset ADMIN_TOKEN
chmod 600 "$ADMIN_KC"

KUBECONFIG="$ADMIN_KC" kubectl auth can-i create jobs -n aok >/dev/null

# docs/for-ai-agents/dejima-access.md section 2.
# Start a Job only when no Running dejima pod exists.
RUNNING=$(KUBECONFIG="$ADMIN_KC" kubectl -n aok get pods \
  -l app=aok-dejima --field-selector=status.phase=Running -o name || true)

if [[ -z "$RUNNING" ]]; then
  JOB="dejima-prepare-$(date +%s)"
  echo "no Running dejima pod; creating Job $JOB"
  KUBECONFIG="$ADMIN_KC" kubectl -n aok create job --from=cronjob/dejima "$JOB"
  KUBECONFIG="$ADMIN_KC" kubectl -n aok wait \
    --for=condition=Ready pod -l job-name="$JOB" --timeout=180s
else
  echo "Running dejima pod found; not creating a Job"
fi

KUBECONFIG="$ADMIN_KC" kubectl -n aok get pods -l app=aok-dejima -o wide

for i in $(seq 1 60); do
  if ssh "${SSH_OPTS[@]}" "$SSH_TARGET" true >/dev/null 2>&1; then
    break
  fi
  if [[ "$i" -eq 60 ]]; then
    echo "SSH to $SSH_TARGET did not become ready" >&2
    exit 1
  fi
  sleep 1
done

# docs/for-ai-agents/dejima-access.md section 8.
# Build on devpod. Copy only rcs380. Do not start the emulator here.
RCS380_TARGET_DIR=${RCS380_TARGET_DIR:-"$OPENCODE_DIR/rcs380-target"}
(
  cd "$REPO/tools/rcs380"
  CARGO_TARGET_DIR="$RCS380_TARGET_DIR" cargo build --release --locked
)
scp "${SCP_OPTS[@]}" "$RCS380_TARGET_DIR/release/rcs380" "$SSH_TARGET:/tmp/rcs380.new"
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" \
  'pkill -x rcs380 || true; mv /tmp/rcs380.new /tmp/rcs380; chmod +x /tmp/rcs380'
echo "prepared /tmp/rcs380"

# docs/for-ai-agents/dejima-access.md section 3 and 4.
# Static pm5proxy. pm5ctl and pm5flash stay on devpod.
if [[ ! -d "$REPO/host/cmd/proxy" ]]; then
  echo "cmd/proxy is missing; stop" >&2
  exit 1
fi

PM5PROXY_OUT=${PM5PROXY_OUT:-"$OPENCODE_DIR/pm5proxy"}
(
  cd "$REPO/host"
  CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
    go build -trimpath -o "$PM5PROXY_OUT" ./cmd/proxy
  go build -trimpath -o "$OPENCODE_DIR/pm5ctl" ./cmd/pm5ctl
  go build -trimpath -o "$OPENCODE_DIR/pm5flash" ./cmd/pm5flash
)

scp "${SCP_OPTS[@]}" "$PM5PROXY_OUT" "$SSH_TARGET:/tmp/pm5proxy.new"

# docs/for-ai-agents/dejima-access.md section 7.
# The device node returns to root:dialout 0660 on re-enumeration.
for i in $(seq 1 30); do
  if ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'test -e /dev/ttyACM0' >/dev/null 2>&1; then
    break
  fi
  if [[ "$i" -eq 30 ]]; then
    echo "/dev/ttyACM0 did not appear in dejima" >&2
    exit 1
  fi
  sleep 1
done
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'sudo -n chmod 666 /dev/ttyACM0'

ssh "${SSH_OPTS[@]}" "$SSH_TARGET" \
  "pkill -x pm5proxy || true; sleep 1; mv /tmp/pm5proxy.new /tmp/pm5proxy; chmod +x /tmp/pm5proxy; nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:$PROXY_PORT >/tmp/pm5proxy.log 2>&1 < /dev/null &"
sleep 1
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'tail -3 /tmp/pm5proxy.log' >&2 || true

# docs/for-ai-agents/dejima-access.md section 5.
start_tunnel() {
  if [[ -f "$TUNNEL_PID" ]]; then
    local pid
    pid=$(cat "$TUNNEL_PID" 2>/dev/null || true)
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      return 0
    fi
    rm -f "$TUNNEL_PID"
  fi

  if "$OPENCODE_DIR/pm5ctl" -port "tcp://127.0.0.1:$LOCAL_PORT" ping >/dev/null 2>&1; then
    return 0
  fi

  nohup ssh -N "${SSH_OPTS[@]}" -o ExitOnForwardFailure=yes -o ServerAliveInterval=15 \
    -L "$LOCAL_PORT:127.0.0.1:$PROXY_PORT" "$SSH_TARGET" \
    >"$OPENCODE_DIR/ssh-tunnel.log" 2>&1 &
  echo $! >"$TUNNEL_PID"
}

start_tunnel

for i in $(seq 1 30); do
  if "$OPENCODE_DIR/pm5ctl" -port "tcp://127.0.0.1:$LOCAL_PORT" ping >/dev/null 2>&1; then
    # docs/for-ai-agents/dejima-access.md section 6.
    rm -f "$DEVPOD_KC" "$ADMIN_KC"
    echo "proxy is reachable on tcp://127.0.0.1:$LOCAL_PORT"
    exit 0
  fi
  sleep 1
done

echo "pm5ctl cannot reach the proxy; inspect /tmp/pm5proxy.log via SSH" >&2
exit 1
