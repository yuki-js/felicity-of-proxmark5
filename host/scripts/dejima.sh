#!/usr/bin/env bash
# Dejima bring-up for the PM5 and RC-S380.
#
# This script follows docs/for-ai-agents/dejima-access.md:
# - kubectl is used only for the temporary kubeconfig, Job creation, and pod
#   lookup.
# - SSH and scp are used for the proxy and RC-S380.
# - kubectl exec and kubectl cp are never used.
#
# Usage:
#   ./host/scripts/dejima.sh up
#   ./host/scripts/dejima.sh flash [firmware.bin]
#   ./host/scripts/dejima.sh rcs380 [emulate|poll [seconds]|field [seconds]|carrier [seconds]]
#   ./host/scripts/dejima.sh status
#
# "up" is idempotent: it reuses a running dejima pod and an existing proxy
# tunnel. "flash" restarts the proxy after each USB re-enumeration.

set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
TMP=${DEJIMA_TMP:-/tmp/opencode}
SSH_HOST=${DEJIMA_SSH_HOST:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${DEJIMA_SSH_PORT:-22}
NAMESPACE=${DEJIMA_NAMESPACE:-aok}
CRONJOB=${DEJIMA_CRONJOB:-dejima}
PROXY_PORT=${PM5_PROXY_PORT:-4000}
GO=${GO:-go}
CARGO=${CARGO:-cargo}

KUBECONFIG_DEV="$TMP/devpod-kubeconfig"
KUBECONFIG_ADMIN="$TMP/admin-kubeconfig"
TUNNEL_PID="$TMP/dejima-tunnel.pid"
PROXY_BIN="$TMP/pm5proxy"
CTL_BIN="$TMP/pm5ctl"
FLASH_BIN="$TMP/pm5flash"
RCS380_BIN="$TMP/rcs380"

log() {
    printf 'dejima: %s\n' "$*" >&2
}

die() {
    log "$*"
    exit 1
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "missing command: $1"
}

resolve_tools() {
    if ! command -v "$GO" >/dev/null 2>&1; then
        local candidate
        for candidate in /tmp/opencode/go/bin/go /usr/local/go/bin/go; do
            if [ -x "$candidate" ]; then
                GO=$candidate
                break
            fi
        done
    fi
    if ! command -v "$CARGO" >/dev/null 2>&1; then
        local candidate
        for candidate in /tmp/opencode/cargo-home/bin/cargo "$HOME/.cargo/bin/cargo"; do
            if [ -x "$candidate" ]; then
                CARGO=$candidate
                break
            fi
        done
    fi
    if [ -d /tmp/opencode/rustup ]; then
        export RUSTUP_HOME=${DEJIMA_RUSTUP_HOME:-/tmp/opencode/rustup}
    fi
    if [ -d /tmp/opencode/cargo-home ]; then
        export CARGO_HOME=${DEJIMA_CARGO_HOME:-/tmp/opencode/cargo-home}
    fi
}

ssh_run() {
    ssh -p "$SSH_PORT" -o BatchMode=yes -o ConnectTimeout=15 "$SSH_HOST" "$@"
}

scp_to() {
    scp -P "$SSH_PORT" -o BatchMode=yes -o ConnectTimeout=15 "$1" "$SSH_HOST:$2"
}

make_kubeconfigs() {
    if [ -f "$KUBECONFIG_ADMIN" ] && [ -f "$KUBECONFIG_DEV" ]; then
        return 0
    fi

    need kubectl
    [ -r /var/run/secrets/kubernetes.io/serviceaccount/token ] ||
        die "service account token is not readable"

    local token admin
    token=$(cat /var/run/secrets/kubernetes.io/serviceaccount/token)

    KUBECONFIG=$KUBECONFIG_DEV kubectl config set-cluster local \
        --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true >/dev/null
    KUBECONFIG=$KUBECONFIG_DEV kubectl config set-credentials sa --token="$token" >/dev/null
    KUBECONFIG=$KUBECONFIG_DEV kubectl config set-context local --cluster=local --user=sa >/dev/null
    KUBECONFIG=$KUBECONFIG_DEV kubectl config use-context local >/dev/null
    unset token
    chmod 600 "$KUBECONFIG_DEV"

    admin=$(KUBECONFIG=$KUBECONFIG_DEV kubectl -n devpod create token devpod-admin)
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl config set-cluster local \
        --server=https://10.96.0.1:443 --insecure-skip-tls-verify=true >/dev/null
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl config set-credentials admin --token="$admin" >/dev/null
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl config set-context local --cluster=local --user=admin >/dev/null
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl config use-context local >/dev/null
    unset admin
    chmod 600 "$KUBECONFIG_ADMIN"
}

find_or_start_pod() {
    local pod job
    pod=$(KUBECONFIG=$KUBECONFIG_ADMIN kubectl -n "$NAMESPACE" get pods \
        -l app=aok-dejima -o jsonpath='{.items[0].metadata.name}' 2>/dev/null || true)
    if [ -n "$pod" ]; then
        printf '%s\n' "$pod"
        return 0
    fi

    job="dejima-manual-$(date +%s)"
    log "starting $job"
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl -n "$NAMESPACE" create job \
        --from="cronjob/$CRONJOB" "$job" >/dev/null
    KUBECONFIG=$KUBECONFIG_ADMIN kubectl -n "$NAMESPACE" wait \
        --for=condition=Ready pod -l "job-name=$job" --timeout=180s >/dev/null
    pod=$(KUBECONFIG=$KUBECONFIG_ADMIN kubectl -n "$NAMESPACE" get pods \
        -l "job-name=$job" -o jsonpath='{.items[0].metadata.name}')
    [ -n "$pod" ] || die "pod did not appear for $job"
    printf '%s\n' "$pod"
}

wait_ssh() {
    local i
    for i in $(seq 1 60); do
        if ssh_run true >/dev/null 2>&1; then
            return 0
        fi
        sleep 1
    done
    die "SSH to $SSH_HOST did not become ready"
}

wait_tty() {
    local i
    for i in $(seq 1 30); do
        if ssh_run 'test -e /dev/ttyACM0' >/dev/null 2>&1; then
            return 0
        fi
        sleep 1
    done
    die "/dev/ttyACM0 did not appear in dejima"
}

fix_tty() {
    wait_tty
    if ! ssh_run 'sudo -n chmod 666 /dev/ttyACM0' >/dev/null 2>&1; then
        die "cannot chmod /dev/ttyACM0 via SSH; see docs/for-ai-agents/dejima-access.md section 7"
    fi
}

fix_rcs380_node() {
    local line bus dev
    line=$(ssh_run 'lsusb -d 054c:06c1' 2>/dev/null || true)
    [ -n "$line" ] || return 0
    bus=$(printf '%s\n' "$line" | sed -n 's/^Bus \([0-9][0-9]*\) Device \([0-9][0-9]*\).*/\1/p')
    dev=$(printf '%s\n' "$line" | sed -n 's/^Bus \([0-9][0-9]*\) Device \([0-9][0-9]*\).*/\2/p')
    [ -n "$bus" ] && [ -n "$dev" ] || return 0
    ssh_run "sudo -n chmod 666 /dev/bus/usb/$bus/$dev" >/dev/null 2>&1 || true
}

build_tools() {
    need "$GO"
    mkdir -p "$TMP"
    log "building pm5proxy, pm5ctl, pm5flash"
    (cd "$ROOT/host" && CGO_ENABLED=0 GOOS=linux GOARCH=amd64 \
        "$GO" build -trimpath -o "$PROXY_BIN" ./cmd/proxy)
    (cd "$ROOT/host" && "$GO" build -trimpath -o "$CTL_BIN" ./cmd/pm5ctl)
    (cd "$ROOT/host" && "$GO" build -trimpath -o "$FLASH_BIN" ./cmd/pm5flash)
}

start_proxy() {
    fix_tty
    [ -x "$PROXY_BIN" ] || die "missing $PROXY_BIN; run up first"
    log "copying and restarting pm5proxy"
    scp_to "$PROXY_BIN" /tmp/pm5proxy.new
    ssh_run 'pkill -x pm5proxy || true; sleep 1; mv /tmp/pm5proxy.new /tmp/pm5proxy; chmod +x /tmp/pm5proxy; nohup /tmp/pm5proxy -serial /dev/ttyACM0 -listen 0.0.0.0:4000 >/tmp/pm5proxy.log 2>&1 < /dev/null &'
    sleep 1
    ssh_run 'tail -3 /tmp/pm5proxy.log' >&2 || true
}

stop_tunnel() {
    if [ -f "$TUNNEL_PID" ]; then
        local pid
        pid=$(cat "$TUNNEL_PID" 2>/dev/null || true)
        if [ -n "$pid" ]; then
            kill "$pid" 2>/dev/null || true
        fi
        rm -f "$TUNNEL_PID"
    fi
}

start_tunnel() {
    local pid
    if [ -f "$TUNNEL_PID" ]; then
        pid=$(cat "$TUNNEL_PID" 2>/dev/null || true)
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            return 0
        fi
        rm -f "$TUNNEL_PID"
    fi

    if "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" ping >/dev/null 2>&1; then
        return 0
    fi

    log "opening SSH local forward on port $PROXY_PORT"
    nohup ssh -N -p "$SSH_PORT" -o BatchMode=yes -o ExitOnForwardFailure=yes \
        -o ServerAliveInterval=15 \
        -L "$PROXY_PORT:127.0.0.1:$PROXY_PORT" "$SSH_HOST" \
        >"$TMP/ssh-tunnel.log" 2>&1 &
    echo $! >"$TUNNEL_PID"
}

wait_ping() {
    local i
    for i in $(seq 1 30); do
        if "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" ping >/dev/null 2>&1; then
            rm -f "$KUBECONFIG_DEV" "$KUBECONFIG_ADMIN"
            log "proxy is reachable on tcp://127.0.0.1:$PROXY_PORT"
            return 0
        fi
        sleep 1
    done
    die "pm5ctl cannot reach the proxy; inspect /tmp/pm5proxy.log via SSH"
}

up() {
    need kubectl
    need ssh
    need scp
    resolve_tools
    make_kubeconfigs
    local pod
    pod=$(find_or_start_pod)
    log "pod=$pod"
    wait_ssh
    build_tools
    start_proxy
    start_tunnel
    wait_ping
}

flash() {
    local image=${1:-"$ROOT/firmware/target/thumbv7em-none-eabi/release/felicity-pm5.bin"}
    [ -f "$image" ] || die "firmware image not found: $image"
    resolve_tools
    if [ ! -x "$CTL_BIN" ] || [ ! -x "$FLASH_BIN" ]; then
        build_tools
    fi

    if ! "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" ping >/dev/null 2>&1; then
        up
    fi

    log "rebooting into the PM5 bootrom"
    "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" reboot-bootloader >/dev/null 2>&1 || true
    sleep 3
    fix_tty
    start_proxy

    log "flashing $image"
    "$FLASH_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" -image "$image" | tail -1
    sleep 6
    fix_tty
    start_proxy
    wait_ping
    "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" info
}

rcs380() {
    local mode=${1:-emulate}
    shift || true
    resolve_tools
    need "$CARGO"
    need ssh
    need scp

    if [ ! -x "$CTL_BIN" ]; then
        up
    fi
    if ! "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" ping >/dev/null 2>&1; then
        up
    fi

    log "building rcs380"
    (cd "$ROOT/tools/rcs380" && "$CARGO" build --release --locked >/dev/null)
    cp "$ROOT/tools/rcs380/target/release/rcs380" "$RCS380_BIN"
    fix_rcs380_node
    scp_to "$RCS380_BIN" /tmp/rcs380.new

    local args="$mode"
    if [ "$#" -gt 0 ]; then
        args="$args $*"
    fi
    ssh_run "pkill -x rcs380 || true; sleep 1; mv /tmp/rcs380.new /tmp/rcs380; chmod +x /tmp/rcs380; nohup /tmp/rcs380 $args >/tmp/rcs380.log 2>&1 < /dev/null &"
    sleep 1
    ssh_run 'tail -5 /tmp/rcs380.log' || true
}

status() {
    if [ -x "$CTL_BIN" ]; then
        "$CTL_BIN" -port "tcp://127.0.0.1:$PROXY_PORT" ping || true
    fi
    ssh_run 'pgrep -af pm5proxy || true; tail -3 /tmp/pm5proxy.log' || true
}

usage() {
    sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
}

case "${1:-}" in
    up)
        shift
        up
        ;;
    flash)
        shift
        flash "$@"
        ;;
    rcs380)
        shift
        rcs380 "$@"
        ;;
    status)
        shift
        status
        ;;
    "" | -h | --help)
        usage
        ;;
    *)
        usage
        exit 2
        ;;
esac
