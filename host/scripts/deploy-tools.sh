#!/usr/bin/env bash
# Build host tools on devpod and copy the dejima-side binaries.
# Requires dejima SSH to be reachable.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=${REPO:-$(cd -- "$SCRIPT_DIR/../.." && pwd)}
OPENCODE_DIR=${OPENCODE_DIR:-/tmp/opencode}

SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}
SCP_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -P "$SSH_PORT")
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -p "$SSH_PORT")

mkdir -p "$OPENCODE_DIR"

RCS380_TARGET_DIR=${RCS380_TARGET_DIR:-"$OPENCODE_DIR/rcs380-target"}
(
  cd "$REPO/tools/rcs380"
  CARGO_TARGET_DIR="$RCS380_TARGET_DIR" cargo build --release --locked
)
scp "${SCP_OPTS[@]}" "$RCS380_TARGET_DIR/release/rcs380" "$SSH_TARGET:/tmp/rcs380.new"
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" \
  'pkill -x rcs380 || true; mv /tmp/rcs380.new /tmp/rcs380; chmod +x /tmp/rcs380'
echo "prepared /tmp/rcs380"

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
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'mv /tmp/pm5proxy.new /tmp/pm5proxy; chmod +x /tmp/pm5proxy'
echo "deployed pm5proxy/pm5ctl/pm5flash"
