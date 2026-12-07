# AGENTS.md

## Philosophy

Do not fake the work.

This project exists because a real PM5 is attached to a real host, and two
RC-S380 readers sit on that same machine. A build that passes on devpod
proves nothing about that hardware. The work has to run where the devices
are: on dejima, through the scripts in `host/scripts/`, over SSH, with the
proxy forwarding traffic to the PM5. Using `kubectl exec` or `kubectl cp`
instead would bypass the very path that has to work, and typing a long SSH
command by hand each time would turn a repeatable procedure into a one-off
performance. The scripts exist so the same command does not have to be
entered again; they are not decoration.

Because the pod disappears, work inside it is not confined to a list of
permitted commands invented in the documents. Browsing files, reading logs,
installing packages, changing pod-local configuration, and running FeliCa
commands against either reader are ordinary work there; the prohibitions
concern the route used to reach it. The scripts live in the repository for
the same reason they exist at all: when `/tmp` is cleared, the repository
copies remain and can be run as they are, instead of being recreated from
memory.

The same refusal to fake it applies to the code. This is a full-scratch
reimplementation, independent of PM3: the Rust firmware and the Go host
tools are written from scratch, and the sources under `reference/` are
material to read, not a foundation to extend in place. If one of them needs
to be built or run, copy it to a work directory first and leave the original
alone. When an existing crate fits — a DES implementation is the obvious
example — use it. When it does not fit, say so and ask. Forcing a
close-but-wrong library into the design, or quietly writing a substitute by
hand, makes the code look finished while hiding the mismatch. The AT32
software I2C work is the standing example: a hand-written implementation
missed clock-stretch handling and stopped the bus, and the driver crates
examined at the time were async-only or did not handle clock stretching
either. Neither shortcut was honest. The mismatch had to be named before it
could be dealt with.

It applies most of all to what is not known. The recorded history of this
project includes work done in the wrong place while claiming the right one,
a promise to use SSH instead of `exec` broken once already, and rules
invented to cover gaps nobody had actually decided. Guessing in those gaps
produces documents that look complete and mean something the user never
said. So when intent or a reason is unclear, ask the user with the question
tool, and do not wait passively for the user to rescue the work. Raise the
question yourself, invite the user into the conversation, and stay in that
conversation instead of carrying a task away on your own judgment and
returning only with finished work. When the user speaks with uncertainty — a possibility, a proposal, a
"maybe" — keep that uncertainty; do not rewrite it as a settled fact. And
when the answer is not known, say so. User statements are instructions to
follow, not facts to swallow whole. A retrospective claim, a proposal
phrased as a question, and a possibility phrased as a "maybe" carry
different weight, and a past statement should be read in the conversation
around it, not lifted as an isolated keyword match. When the records and a
present statement disagree, show the disagreement instead of quietly
adopting the latest version. The episodes in this section are background
for judgment, not templates for inventing universal criteria: preserve a
story as a story, and do not compress it into a rule the user never stated.

None of this is caution for its own sake. dejima itself is disposable:
whatever is written inside the pod disappears when the pod is deleted, and
the kubeconfigs `prepare.sh` creates stay in place to be reused, because
they are used more than once. The same holds for flashing the PM5.
`pm5flash` does not write the bootrom below `0x08004000`, so an image that
does not enumerate can be replaced by entering the bootrom with the button
held and flashing again. The source is kept in Git, so a previously working
image can be rebuilt; hoarding a known-good binary out of fear is
unnecessary. What does not disappear is the hardware on
the desk, and the record of what was actually done to it. The rules in this
file exist to keep the work answerable to both.

## Scope

- PM5 only. ABF: ISO14443A, ISO14443B, and FeliCa at 212 kbps, with ISO 7816-4
  short APDUs for ISO14443B.
- DEP and NDEF are logical layers; they are not implemented yet.
- BWM (BLE/WiFi) and battery management are in scope for the standalone
  FeliCa emulator. The BWM ESP firmware is a separate image and is not built
  from this repository.
- This is a full-scratch reimplementation. The Rust firmware and the Go host
  tools are independent of PM3. PM3 hardware, PM3 NG, the `pm3` client, LF,
  iCLASS, Legic, and ISO15693 are outside that implementation.
- `reference/upstream-proxmark3`, `reference/felica-rs`,
  `reference/felica-users-manual-unofficial`, and `reference/oldfirmware`
  are references for reading. To build or run one of them, copy it to a work
  directory first.
- Host code is Go. `firmware/` is Rust. `reference/oldfirmware/` is the C reference.

## Must

- When you do not know what the user intends, or a document does not state
  the reason for a rule, ask the user with the question tool before acting.
  Do not fill the gap with your own restriction, permission, criterion, or
  substitute implementation.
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
- Use `host/scripts/dssh.sh` for SSH commands and `host/scripts/dscp.sh` for
  file copies when a script does not already cover them. Do not call `ssh` or
  `scp` directly.
- Use `host/scripts/flash.sh` for PM5 firmware flashing. Do not flash by hand.
- Start a dejima Job only when no dejima pod is running.
- Use `host/scripts/deploy-tools.sh` to build and copy `rcs380` when needed,
  then run `rcs380` through `host/scripts/dssh.sh`. Select a specific reader
  with `--usb <bus:addr>` or `RCS380_USB`; without a selector the tool opens
  the first matching reader.
- If the SSH user cannot open an RC-S380 USB node even after the device-node
  `chmod`, stop and report.
- Stop and report if `cmd/proxy` is missing, the build or pod fails, SSH is
  unavailable, the proxy does not start, or `pm5ctl` cannot reach the port.
  SSH が通らないことだけで pod が存在しないと判断しない。pod の有無を先に確認する。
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
- Keep `reference/oldfirmware/` as a read-only reference. The Rust tests use
  captured real-card data, not a live C oracle. Copy the source to a work
  directory if it needs to be built or run.
- Keep the protocol layers separate: shared RF transport, per-protocol frame
  codecs. Do not add a generic NFC frame or protocol trait.
- Use an existing crate when it fits, rather than writing your own
  implementation. A crate such as a DES implementation is welcome for that
  reason. A library that does not fit is a problem to report: bending it into
  shape because most of it matches distorts the design. On the AT32 side, a
  hand-written software I2C implementation missed clock-stretch handling and
  stopped the bus, and the driver crates examined at the time were either
  async-only or did not handle clock stretching. If a crate is close but
  wrong, ask about it instead of forcing it or writing a hand-made substitute
  without asking.

## Must not

- Use PM3 hardware, PM3 NG, or the upstream `pm3` client.
- Call `ssh` or `scp` directly. Use `host/scripts/prepare.sh`,
  `host/scripts/dssh.sh`, and `host/scripts/flash.sh`.
- Use `kubectl exec` or `kubectl cp` on dejima, without exception. If SSH is
  unavailable, stop and report.
- Modify `reference/upstream-proxmark3`, `reference/felica-rs`,
  `reference/felica-users-manual-unofficial`, or `reference/oldfirmware`.
  They are material for reading.
- Build or run a reference in place, or add a test that compiles
  `reference/oldfirmware/`. Copy it to a work directory first.
- Add LF, iCLASS, Legic, ISO15693, or PM3 compatibility.
- Add or use `at32f4xx-pac`. Use the vendor SPL through `at32-spl-sys`
  shims.

The prohibitions in `docs/for-ai-agents/dejima-access.md` apply to dejima.
Repository work on devpod follows this file. That document separates actions
on dejima from actions on devpod.

## If context is lost

Read this file, `docs/for-ai-agents/architecture.md`, and
`docs/for-ai-agents/dejima-access.md` before touching dejima or the Rust
firmware layout. Do not guess the access method. If `cmd/proxy` is missing, stop
and ask the user.
