#!/usr/bin/env bash
# Ensure the dejima pod is running and SSH is reachable.
# Use this only when dejima is not ready.
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO=${REPO:-$(cd -- "$SCRIPT_DIR/../.." && pwd)}
OPENCODE_DIR=${OPENCODE_DIR:-/tmp/opencode}

SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}

DEVPOD_KC="$OPENCODE_DIR/devpod-kubeconfig"
ADMIN_KC="$OPENCODE_DIR/admin-kubeconfig"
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
    echo "dejima SSH is ready"
    exit 0
  fi
  sleep 1
done

echo "SSH to $SSH_TARGET did not become ready" >&2
exit 1
