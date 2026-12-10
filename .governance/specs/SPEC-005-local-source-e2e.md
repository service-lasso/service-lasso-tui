# SPEC-005: Local source TUI E2E

Issue #42. `scripts/run-local-e2e.mjs` builds the TUI from a clean checkout,
starts a disposable real Core from a pinned clean Core checkout, and drives the
binary in a real terminal (POSIX PTY on Linux/macOS, pinned pywinpty ConPTY on
Windows).

- E2E001: build with the Go version pinned in `go.mod`; record the TUI revision and binary SHA-256 and
  the Core revision.
- E2E002: wait for the UI before sending keys; check help, `Esc`, navigation,
  narrow layout, resize, reconnect (by Core request counts) and `q` with the
  real child exit status.
- E2E003: keep raw terminal output and the token private; the public summary
  has outcomes, provenance, timing and a token-leak check. The runner always
  stops the Core fixture and checks its credential file is removed.
- E2E004: `--suite all` runs the v2 read smoke, forms, cancellation, parity,
  fleet, Admin projections and managed terminal probes. `--suite admin` runs
  the five global Admin projection journeys (SPEC-190). `--suite v2` runs the
  overview/global-read smoke and `--suite terminal` runs the managed terminal
  probe.
