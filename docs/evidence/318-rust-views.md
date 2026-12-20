# #318 · Rust live operator views

## Linux integration

The binary runs against Core by default. Fixtures require an explicit
`--demo`. Tests use the same controller and rendering path for both sources.

- `rust/tests/terminal.py` drives the real terminal binary on a 120×30 Linux
  PTY with a private loopback HTTP server. It verifies the local auth header,
  mouse navigation, detail and log reads, continuation and a new search,
  26 inventory entries split into runtime requests of 25 and 1, Graph,
  stale and denied reads, quit during a pending read and terminal cleanup.
- TestBackend checks at 80×24 and 172×48 cover cross-view identity, editor
  ownership, history, input below minimum size and closed failure states.
  Negative tests change snapshot ID, revision, expiry, row ID and cursor.
  The library tests exercise fragmented graphs, cycles, missing nodes,
  partial data, typed envelopes, runtime scope and input handling.
- Run the formatter, strict Clippy, locked workspace tests and both build
  profiles as described in the Rust README. Run the terminal test against
  the release executable as well. Go checks use `go test -mod=readonly ./...`
  and a source build of `./cmd/service-lasso-tui`. Hosted results are recorded
  on the issue and pull requests. Native PTY proof here is Linux only.

## Source-built Core

Used an isolated checkout of Core at
`929f6f89ef73cca9625dc9704a37b4bd569a4528` with its ordinary
`scripts/operator-e2e-fixture.mjs` build. The artifact SHA-256 was
`b27ce0664dbcab165c8abe0a47d0c23a244618aac555557b361c6fd59f69509f`.

1. Copy the echo-service and node-sample-service manifests to the private
   services root with autostart disabled. Seed each runtime service.log
   with 32 complete timestamped JSON lines alternating stdout and stderr.
   These are controlled log inputs. No service start or mutation is tested.
2. Use the private fixture URL and environment token on a 140×36 PTY.
   Confirm both services in Stack, open details and check provider and
   definition. Open logs and confirm the newest event. Page back to the
   first event, return to the newer page, filter stderr and search for
   a specific record. Verify Dashboard health and uptime tiles, Graph node
   and impact controls, then quit and verify terminal restoration.
3. Debug and optimized clients passed the sequence. The fixture reported
   passed and complete cleanup, closed ports, credentials removed and no
   forced termination. No fixture token, server payload or log file is
   checked in.

The source smoke covers the actual projection routes on a small workspace.
The 26-service batching proof uses controlled HTTP responses. The existing
inventory cap caveat in the Rust README still applies.
