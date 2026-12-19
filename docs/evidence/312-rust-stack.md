# #312 · Read-only Rust Stack evidence

## Linux source integration

The Rust application was assembled from the #312 workspace and reviewed
#313 and #314 libraries. Local development used Rust 1.99.0. The final PR
records the integration head and hosted status.

- Workspace formatter, locked strict Clippy, tests, debug build and optimized
  client build passed. The existing Go suite and source build passed.
- The executable test in `rust/tests/terminal.py` exercises Linux terminal
  settings, alternate screen and mouse modes. The private HTTP server checks
  the request path, filter, limit and local admin header. It returns a service,
  a temporary failure, a denied read and a recovered inventory, then holds a
  read open while the client exits. No demo fallback or raw error appeared.
- Stack buffer tests cover keyboard and pointer input, refresh reordering,
  minimum size and large inventories independently from the transport.
- The single-page cap is a tracked Core limitation, [service-lasso/service-lasso#2166](https://github.com/service-lasso/service-lasso/issues/2166).
  Large UI fixtures do not establish large live inventory support.

## Ordinary source-built Core smoke

A separate clean Core checkout at
`929f6f89ef73cca9625dc9704a37b4bd569a4528` was installed with
`npm ci --ignore-scripts --no-audit --no-fund` and started with Core's
`scripts/operator-e2e-fixture.mjs` in build mode. Its receipt identified a
clean source-built ordinary smoke with artifact SHA-256
`b27ce0664dbcab165c8abe0a47d0c23a244618aac555557b361c6fd59f69509f`.
The fixture owned an isolated loopback listener and private state.

1. Run the executable on a 140×36 PTY against the fixture URL. Supply the
   temporary credential by environment only. The initially empty inventory
   produced the Empty state.
2. Copy the Core checkout's echo-service and node-sample-service manifests
   into the fixture's private services root with autostart disabled. No
   service was started. Send Ctrl+R. The client reported Current and displayed
   both IDs. Server observations showed authenticated GET requests to
   /api/operator/v2/services with status 200.
3. Exit with q and compare terminal attributes to their original values.
   Repeat the populated read with the optimized Rust build. Both restored
   the terminal and displayed no credential.

This verifies an ordinary source instance on Linux. It does not verify
installed packages, remote login, mutation authority, native releases or
feature parity with the shipped Go client.
