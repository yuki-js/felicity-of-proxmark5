#!/usr/bin/env bash
# Flash the PM5 through the dejima proxy.
#
# This uses docs/for-ai-agents/dejima-access.md section 9. It reboots into the
# bootrom, runs pm5flash on devpod through the proxy, and verifies the
# application afterwards. It never uses kubectl exec or kubectl cp.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=${REPO:-$(cd -- "$SCRIPT_DIR/../.." && pwd)}
TMP=${DEJIMA_TMP:-/tmp/opencode}
PORT=${PM5_PROXY_PORT:-4000}

IMAGE=${1:-"$REPO/firmware/target/thumbv7em-none-eabi/release/felicity-pm5.bin"}

if [[ ! -f "$IMAGE" ]]; then
  echo "firmware image not found: $IMAGE" >&2
  exit 1
fi

pm5ctl() {
  "$TMP/pm5ctl" -port "tcp://127.0.0.1:$PORT" "$@"
}

"$SCRIPT_DIR/prepare.sh"

echo "rebooting into the PM5 bootrom"
pm5ctl reboot-bootloader >/dev/null 2>&1 || true
sleep 3

"$SCRIPT_DIR/prepare.sh"

echo "flashing $IMAGE"
"$TMP/pm5flash" -port "tcp://127.0.0.1:$PORT" -image "$IMAGE" | tail -1

sleep 6
"$SCRIPT_DIR/prepare.sh"
pm5ctl info
