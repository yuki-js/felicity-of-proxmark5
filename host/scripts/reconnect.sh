#!/usr/bin/env bash
# Reconnect pm5proxy after PM5 re-enumeration.
set -euo pipefail

OPENCODE_DIR=/tmp/opencode
SSH_TARGET=user@dejima.aok.svc.cluster.local
SSH_PORT=22
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 -p "$SSH_PORT")

for _ in $(seq 1 5); do
  ssh "${SSH_OPTS[@]}" "$SSH_TARGET" true >/dev/null 2>&1 && break
  sleep 1
done

for _ in $(seq 1 10); do
  ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'test -e /dev/ttyACM0' >/dev/null 2>&1 && break
  sleep 1
done

ssh "${SSH_OPTS[@]}" "$SSH_TARGET" 'sudo -n chmod 666 /dev/ttyACM0'
ssh "${SSH_OPTS[@]}" "$SSH_TARGET" "pkill -x pm5proxy || true; sleep 1; nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:4000 >/tmp/pm5proxy.log 2>&1 < /dev/null &"
sleep 1

if ! (echo >/dev/tcp/127.0.0.1/4000) >/dev/null 2>&1; then
  nohup ssh -N "${SSH_OPTS[@]}" -o ExitOnForwardFailure=yes -o ServerAliveInterval=15 \
    -L 4000:127.0.0.1:4000 "$SSH_TARGET" \
    >"$OPENCODE_DIR/ssh-tunnel.log" 2>&1 < /dev/null &
fi

for _ in $(seq 1 5); do
  (echo >/dev/tcp/127.0.0.1/4000) >/dev/null 2>&1 && exit 0
  sleep 1
done

exit 1
