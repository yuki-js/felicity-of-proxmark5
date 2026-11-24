# AGENTS.md

## Scope

- PM5 only. ABF: ISO14443A, ISO14443B, and FeliCa at 212 kbps, with ISO 7816-4
  short APDUs for ISO14443B.
- DEP and NDEF are logical layers; they are not implemented yet.
- No PM3, PM3 NG, `pm3` client, LF, iCLASS, Legic, or ISO15693.
- `reference/upstream-proxmark3`, `reference/felica-rs`, and
  `reference/oldfirmware` are read-only.
- Host code is Go. `firmware/` is Rust. `reference/oldfirmware/` is the C reference.

## Must

- Read this file and `docs/for-ai-agents/dejima-access.md` before touching
  dejima.
- Use only the procedure in `docs/for-ai-agents/dejima-access.md`.
- Start a dejima Job only when no dejima pod is running.
- Build a static `pm5proxy` from `host/cmd/proxy`, copy only it to
  `/tmp/pm5proxy` via `scp`, and start only it via `ssh` with `/dev/ttyACM0`
  and the TCP port.
- RC-S380 diagnostics are allowed only by section 8 of
  `docs/for-ai-agents/dejima-access.md`. Build `tools/rcs380` on devpod, copy
  it with `scp`, start it via `ssh`, and use SSH for the RC-S380 log and USB
  status. Use it only for the PM5 FeliCa path.
- Use SSH and `scp` for the RC-S380. Do not use `kubectl exec` or
  `kubectl cp` for the RC-S380. If the SSH user cannot open the RC-S380 USB
  node, stop and report.
- Use SSH and `scp` for copying and starting the proxy. Never use
  `kubectl exec` or `kubectl cp`.
- Stop and report if `cmd/proxy` is missing, the build or pod fails, SSH is
  unavailable, the proxy does not start, or `pm5ctl` cannot reach the port.
- Delete temporary kubeconfigs after `pm5ctl` reaches the proxy.
- If `pm5proxy` reports `open /dev/ttyACM0: Permission denied`, read the
  known-failure section in `docs/for-ai-agents/dejima-access.md` before
  changing anything.
- Keep the project PM5-only and PM3-free.
- Reach parity with `reference/oldfirmware/` for FeliCa and the existing host
  commands before adding ISO14443A/B or APDU.
- Read `docs/for-ai-agents/architecture.md` before changing the Rust firmware layout.
- Keep `pm5-core` `no_std` and free of `unsafe` code.
- Add new firmware work only in `firmware/`.
- Treat `reference/oldfirmware/` as a read-only reference. Do not build, run,
  or add tests that compile it. The Rust tests use captured real-card data,
  not a live C oracle.
- Keep the protocol layers separate: shared RF transport, per-protocol frame
  codecs. Do not add a generic NFC frame or protocol trait.
- Ask the user before adding a new crate dependency. State the name, version,
  features, reason, and alternatives, and wait for approval.

## Must not

- Use PM3 hardware, PM3 NG, or the upstream `pm3` client.
- Use `kubectl exec` or `kubectl cp` on dejima, without exception. SSH and
  `scp` are the only copy and start paths. If SSH is unavailable, stop and
  report.
- Run any other command in dejima, including browsing files, reading logs,
  installing packages, reading `/dev/ttyACM0`, changing configuration, or
  deleting the Job/Pod. The only exceptions are the SSH-only proxy start and
  the SSH-only RC-S380 procedure in the dejima-access document.
- Substitute `socat`, `ser2net`, or another proxy.
- Expose the proxy through an Ingress or a public address.
- Print or commit tokens or kubeconfigs.
- Modify `reference/upstream-proxmark3`, `reference/felica-rs`, or
  `reference/oldfirmware`.
- Build or run `reference/oldfirmware/`, or add a test feature that compiles it.
- Run `make` or `cargo` in `reference/upstream-proxmark3`,
  `reference/felica-rs`, or `reference/oldfirmware`, or in any of their
  subdirectories. Build a copy in a work directory when a build is needed.
- Add LF, iCLASS, Legic, ISO15693, or PM3 compatibility.
- Add or use `at32f4xx-pac`. Use the vendor SPL through `at32-spl-sys`
  shims. The existing `pm5-system` import is a legacy vector-table
  dependency; do not add new PAC usage, and remove it when the vector table
  is defined locally.

The restriction applies only to dejima. Repository work is not restricted.

## If context is lost

Read this file, `docs/for-ai-agents/architecture.md`, and
`docs/for-ai-agents/dejima-access.md` before touching dejima or the Rust
firmware layout. Do not guess the access method. If `cmd/proxy` is missing, stop
and ask the user.
