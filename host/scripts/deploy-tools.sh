#!/usr/bin/env bash
# Build host tools on devpod and copy the dejima-side binaries.
# Requires dejima SSH to be reachable.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd -- "$SCRIPT_DIR/../.." && pwd)
OPENCODE_DIR=/tmp/opencode
SSH_TARGET=user@dejima.aok.svc.cluster.local
SSH_PORT=22
SCP_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 -P "$SSH_PORT")
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 -p "$SSH_PORT")

mkdir -p "$OPENCODE_DIR"

(
  cd "$REPO/tools/rcs380"
  CARGO_TARGET_DIR="$OPENCODE_DIR/rcs380-target" cargo build --release --locked
)
scp "${SCP_OPTS[@]}" "$OPENCODE_DIR/rcs380-target/release/rcs380" "$SSH_TARGET:/tmp/rcs380.new"
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" \
  'pkill -x rcs380 || true; mv /tmp/rcs380.new /tmp/rcs380; chmod +x /tmp/rcs380'

(
  cd "$REPO/host"
  CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
    go build -trimpath -o "$OPENCODE_DIR/pm5proxy" ./cmd/proxy
  go build -trimpath -o "$OPENCODE_DIR/pm5ctl" ./cmd/pm5ctl
  go build -trimpath -o "$OPENCODE_DIR/pm5flash" ./cmd/pm5flash
)

scp "${SCP_OPTS[@]}" "$OPENCODE_DIR/pm5proxy" "$SSH_TARGET:/tmp/pm5proxy.new"
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'mv /tmp/pm5proxy.new /tmp/pm5proxy; chmod +x /tmp/pm5proxy'
