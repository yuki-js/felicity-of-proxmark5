#!/usr/bin/env bash
# Reconnect pm5proxy after PM5 re-enumeration.
set -euo pipefail

OPENCODE_DIR=${OPENCODE_DIR:-/tmp/opencode}
SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}
PROXY_PORT=${PM5_PROXY_PORT:-4000}
LOCAL_PORT=${PM5_LOCAL_PORT:-$PROXY_PORT}
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -p "$SSH_PORT")

for _ in $(seq 1 60); do
  ssh "${SSH_OPTS[@]}" "$SSH_TARGET" true >/dev/null 2>&1 && break
  sleep 1
done

for _ in $(seq 1 30); do
  ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'test -e /dev/ttyACM0' >/dev/null 2>&1 && break
  sleep 1
done

ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'sudo -n chmod 666 /dev/ttyACM0'
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" "pkill -x pm5proxy || true; sleep 1; nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:$PROXY_PORT >/tmp/pm5proxy.log 2>&1 < /dev/null &"
sleep 1

(echo >/dev/tcp/127.0.0.1/"$LOCAL_PORT") >/dev/null 2>&1 || \
  nohup ssh -N "${SSH_OPTS[@]}" -o ExitOnForwardFailure=yes -o ServerAliveInterval=15 \
    -L "$LOCAL_PORT:127.0.0.1:$PROXY_PORT" "$SSH_TARGET" \
    >"$OPENCODE_DIR/ssh-tunnel.log" 2>&1 &

for _ in $(seq 1 30); do
  (echo >/dev/tcp/127.0.0.1/"$LOCAL_PORT") >/dev/null 2>&1 && exit 0
  sleep 1
done

exit 1
