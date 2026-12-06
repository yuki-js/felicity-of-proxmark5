# AGENTS.md

## Scope

- PM5 only. ABF: ISO14443A, ISO14443B, and FeliCa at 212 kbps, with ISO 7816-4
  short APDUs for ISO14443B.
- DEP and NDEF are logical layers; they are not implemented yet.
- BWM (BLE/WiFi) and battery management are in scope for the standalone
  FeliCa emulator. The BWM ESP firmware is a separate image and is not built
  from this repository.
- No PM3, PM3 NG, `pm3` client, LF, iCLASS, Legic, or ISO15693.
- `reference/upstream-proxmark3`, `reference/felica-rs`,
  `reference/felica-users-manual-unofficial`, and `reference/oldfirmware`
  are read-only.
- Host code is Go. `firmware/` is Rust. `reference/oldfirmware/` is the C reference.

## Must

- Read this file and `docs/for-ai-agents/dejima-access.md` before touching
  dejima.
- Use only the procedure in `docs/for-ai-agents/dejima-access.md`.
- Use `host/scripts/prepare.sh` only when dejima is not ready. It starts the
  dejima pod if needed and waits for SSH. Do not reimplement the bring-up
  steps by hand.
- Use `host/scripts/deploy-tools.sh` to build host tools on devpod and copy
  `rcs380` / `pm5proxy` to dejima when the tools are missing or need updating.
- Use `host/scripts/reconnect.sh` after PM5 re-enumeration to fix
  `/dev/ttyACM0` permission, restart `pm5proxy`, and restore the local tunnel.
  Do not run `prepare.sh` for this.
- Use `host/scripts/dssh.sh` for SSH commands that
  `docs/for-ai-agents/dejima-access.md` allows. Use `host/scripts/dscp.sh` for
  file copies when a script does not already cover them. Do not call `ssh` or
  `scp` directly.
- Use `host/scripts/flash.sh` for PM5 firmware flashing. Do not flash by hand.
- Start a dejima Job only when no dejima pod is running.
- RC-S380 diagnostics are allowed only by section 6 of
  `docs/for-ai-agents/dejima-access.md`. Use `host/scripts/prepare.sh` to build
  and copy `rcs380`, then use `host/scripts/dssh.sh` only for the commands that
  section 6 allows. Use RC-S380 diagnostics only for the PM5 FeliCa path.
- If the SSH user cannot open the RC-S380 USB node, stop and report.
- Stop and report if `cmd/proxy` is missing, the build or pod fails, SSH is
  unavailable, the proxy does not start, or `pm5ctl` cannot reach the port.
  SSH が通らないことだけで pod が存在しないと判断しない。pod の有無を先に確認する。
- Delete temporary kubeconfigs after `pm5ctl` reaches the proxy.
- If the SSH user cannot open the PM5 `/dev/ttyACM0` or an RC-S380
  `/dev/bus/usb/<bus>/<dev>` node because of permissions, run
  `host/scripts/dssh.sh 'sudo -n chmod 666 <device-node>'` and retry the
  command. For `/dev/ttyACM0`, running `host/scripts/reconnect.sh` is also
  enough because it applies the same fix and restarts `pm5proxy`. This
  `chmod` is permanently allowed.
- Flash the PM5 only by section 7 of `docs/for-ai-agents/dejima-access.md`
  through `host/scripts/flash.sh`. Never use `kubectl exec` or `kubectl cp`.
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
- Call `ssh` or `scp` directly. Use `host/scripts/prepare.sh`,
  `host/scripts/dssh.sh`, and `host/scripts/flash.sh`.
- Use `kubectl exec` or `kubectl cp` on dejima, without exception. If SSH is
  unavailable, stop and report.
- Run any other command in dejima, including browsing files, reading logs,
  installing packages, reading `/dev/ttyACM0`, changing configuration, or
  deleting the Job/Pod. The only exceptions are the commands that
  `docs/for-ai-agents/dejima-access.md` allows through `host/scripts/dssh.sh`:
  the device-node `chmod` in section 5 and the RC-S380 procedure in section 6.
- Substitute `socat`, `ser2net`, or another proxy.
- Expose the proxy through an Ingress or a public address.
- Print or commit tokens or kubeconfigs.
- Modify `reference/upstream-proxmark3`, `reference/felica-rs`,
  `reference/felica-users-manual-unofficial`, or `reference/oldfirmware`.
- Build or run `reference/oldfirmware/`, or add a test feature that compiles it.
- Run `make` or `cargo` in `reference/upstream-proxmark3`,
  `reference/felica-rs`, `reference/felica-users-manual-unofficial`, or
  `reference/oldfirmware`, or in any of their subdirectories. Build a copy in
  a work directory when a build is needed.
- Add LF, iCLASS, Legic, ISO15693, or PM3 compatibility.
- Add or use `at32f4xx-pac`. Use the vendor SPL through `at32-spl-sys`
  shims.

The restriction applies only to dejima. Repository work is not restricted.

## If context is lost

Read this file, `docs/for-ai-agents/architecture.md`, and
`docs/for-ai-agents/dejima-access.md` before touching dejima or the Rust
firmware layout. Do not guess the access method. If `cmd/proxy` is missing, stop
and ask the user.
