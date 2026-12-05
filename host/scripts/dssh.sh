#!/usr/bin/env bash
# Ordinary SSH wrapper for dejima.
#
# This script only hides repeated SSH options and target. It does not add
# permissions. Callers must obey AGENTS.md and
# docs/for-ai-agents/dejima-access.md: no kubectl exec, no kubectl cp, and no
# commands inside dejima beyond the explicitly allowed SSH commands.
set -euo pipefail

SSH_TARGET=${SSH_TARGET:-user@dejima.aok.svc.cluster.local}
SSH_PORT=${SSH_PORT:-22}

if [[ ! "$SSH_PORT" =~ ^[0-9]+$ ]]; then
  echo "SSH_PORT must be numeric" >&2
  exit 1
fi

if [[ $# -eq 0 ]]; then
  echo "usage: dssh <command-for-dejima...>" >&2
  exit 2
fi

exec ssh \
  -o BatchMode=yes \
  -o StrictHostKeyChecking=accept-new \
  -p "$SSH_PORT" \
  "$SSH_TARGET" \
  "$@"
