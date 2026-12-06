#!/usr/bin/env bash
# Flash the PM5 through the dejima proxy.
# Assumes dejima is up, tools are deployed, and pm5proxy/tunnel are reachable.
set -euo pipefail

OPENCODE_DIR=/tmp/opencode
IMAGE=${1:-"$PWD/firmware/target/thumbv7em-none-eabi/release/felicity-pm5.bin"}
SSH_TARGET=user@dejima.aok.svc.cluster.local
SSH_PORT=22
SSH_OPTS=(-o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=5 -p "$SSH_PORT")

pm5ctl() {
  "$OPENCODE_DIR/pm5ctl" -port tcp://127.0.0.1:4000 "$@"
}

restart_proxy() {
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
    (echo >/dev/tcp/127.0.0.1/4000) >/dev/null 2>&1 && return 0
    sleep 1
  done
  return 1
}

echo "rebooting into the PM5 bootrom"
pm5ctl reboot-bootloader >/dev/null 2>&1 || true
sleep 3

restart_proxy

echo "flashing $IMAGE"
"$OPENCODE_DIR/pm5flash" -port tcp://127.0.0.1:4000 -image "$IMAGE" | tr '\r' '\n' | tail -1

sleep 4

restart_proxy

for _ in $(seq 1 15); do
  pm5ctl ping >/dev/null 2>&1 && { pm5ctl info; exit 0; }
  sleep 1
done

echo "pm5ctl cannot reach the PM5 app after flash" >&2
exit 1
