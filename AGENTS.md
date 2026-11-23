# AGENTS.md

## Scope

- PM5 only. FeliCa at 212 kbps and ISO14443B / ISO 7816-4 APDU.
- No PM3, PM3 NG, `pm3` client, LF, iCLASS, Legic, or ISO15693.
- `reference/upstream-proxmark3` and `reference/felica-rs` are read-only.
- Host code is Go; firmware is C.

## Must

- Read this file and `docs/for-ai-agents/dejima-access.md` before touching
  dejima.
- Use only the procedure in `docs/for-ai-agents/dejima-access.md`.
- Start a dejima Job only when no dejima pod is running.
- Build a static `pm5proxy` from `host/cmd/proxy`, copy only it to
  `/tmp/pm5proxy` via `scp`, and start only it via `ssh` with `/dev/ttyACM0`
  and the TCP port.
- Stop and report if `cmd/proxy` is missing, the build or pod fails, SSH is
  unavailable, the proxy does not start, or `pm5ctl` cannot reach the port.
- Delete temporary kubeconfigs after `pm5ctl` reaches the proxy.
- If `pm5proxy` reports `open /dev/ttyACM0: Permission denied`, read the
  known-failure section in `docs/for-ai-agents/dejima-access.md` before
  changing anything.
- Keep the project PM5-only and PM3-free.

## Must not

- Use PM3 hardware, PM3 NG, or the upstream `pm3` client.
- Use `kubectl exec` or `kubectl cp` on dejima, except for the
  `/dev/ttyACM0` permission diagnostic described in
  `docs/for-ai-agents/dejima-access.md`. That exception requires explicit
  approval from the user. SSH and `scp` remain the only copy/start paths.
  If SSH is unavailable, stop and report.
- Run any other command in dejima, including browsing files, reading logs,
  installing packages, reading `/dev/ttyACM0`, changing configuration, or
  deleting the Job/Pod. The only exception is the explicitly approved
  `/dev/ttyACM0` permission diagnostic and fix in the dejima-access
  document.
- Substitute `socat`, `ser2net`, or another proxy.
- Expose the proxy through an Ingress or a public address.
- Print or commit tokens or kubeconfigs.
- Modify `reference/upstream-proxmark3` or `reference/felica-rs`.
- Run `make` or `cargo` in `reference/upstream-proxmark3` or
  `reference/felica-rs`, or in any of their subdirectories. Build a copy in a
  work directory when a build is needed.
- Add LF, iCLASS, Legic, ISO15693, or PM3 compatibility.

The restriction applies only to dejima. Repository work is not restricted.

## If context is lost

Read this file and `docs/for-ai-agents/dejima-access.md` before touching
dejima. Do not guess the access method. If `cmd/proxy` is missing, stop and ask
the user.
