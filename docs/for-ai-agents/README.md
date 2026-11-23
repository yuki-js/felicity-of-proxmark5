# AI agent instructions

Read these before changing the corresponding part of the repository:

- [architecture.md](architecture.md): layer, crate, and module boundaries.
  Read before changing the Rust firmware layout or adding a protocol. The
  document separates owner decisions from working proposals.
- [protocol.md](protocol.md): host <-> PM5 wire contract. Read before adding
  or changing a command. The Go host and `pm5-core` share the command numbers.
- [rc-s380.md](rc-s380.md): RC-S380 RF diagnostic procedure and caveats.
- [dejima-access.md](dejima-access.md): start dejima, copy `pm5proxy`, start
  it, and connect from devpod.

`reference/oldfirmware/` is a read-only C reference. Do not build, run, or add tests
that compile it. The Rust tests use captured real-card data, not a live C
oracle.
