#!/usr/bin/env bash
# SCP wrapper for dejima.
#
# This script only hides repeated SCP options and target. It does not add
# permissions. Callers must obey AGENTS.md and
# docs/for-ai-agents/dejima-access.md.
set -euo pipefail

SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}

if [[ ! "$SSH_PORT" =~ ^[0-9]+$ ]]; then
  echo "SSH_PORT must be numeric" >&2
  exit 1
fi

if [[ $# -lt 2 ]]; then
  echo "usage: dscp <src> <dst>" >&2
  exit 2
fi

exec scp \
  -o BatchMode=yes \
  -o StrictHostKeyChecking=accept-new \
  -P "$SSH_PORT" \
  "$@"
