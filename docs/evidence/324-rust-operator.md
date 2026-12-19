# #324 · Live Rust operator evidence

Integration covers SPEC-324 SHELL-1..4 and uses the connection, visual and
lifecycle changes in #327, #326 and #325. See the linked integration PR for
the exact reviewed commit and hosted results. No deployment or release.

## Local Linux proof

- Run the locked commands in the Rust README, including strict Clippy,
  workspace tests, debug and optimized builds and the terminal harness.
  Run the Go suite and source build with `-mod=readonly`.
- The HTTP PTY test exercises discovery, identity binding, a masked bracketed
  paste, runtime batches, scoped logs, detail, Graph and Catalog. It checks
  rejection of an empty confirmation followed by exactly one execute and a
  separate successful operation read. The denial, stale data, retry, cleanup
  and pending-exit paths remain covered.
- UI buffer tests exercise navigation, command search, selection and log
  ownership, demo isolation, topology, runtime history and minimum dimensions.
  The library suites exercise page binding, lifecycle admission, uncertain
  dispatch, changed identities and terminal outcomes.
- With the optimized client in a 144×42 terminal, open setup, connect to
  the default endpoint and use F6 to switch to the other local development
  Core and back. Both 17883 (3 services) and 17884 (17 services) accepted
  the unauthenticated local connection under their own policies. Verified
  current inventory, details, logs, runtime coverage, graph, Inbox, Queue,
  Audit, Browse, Installed, Network, Routes, Telemetry, Security and MCP.
  Resize below 80×24 and restore to 80×24. These two instances received
  read requests only. Counts describe this run and are not client defaults.

## Disposable source Core

A clean detached checkout of Core at
`929f6f89ef73cca9625dc9704a37b4bd569a4528` used
`npm ci --ignore-scripts --no-audit --no-fund` and the ordinary
`scripts/operator-e2e-fixture.mjs` source build. The artifact SHA-256 was
`b27ce0664dbcab165c8abe0a47d0c23a244618aac555557b361c6fd59f69509f`.

1. Create one private rust-proof manifest inside the new fixture services
   directory. Use the system Python interpreter with a 90-second sleep,
   process health, enabled true and autostart false. Use only this isolated
   fixture URL and its temporary credential in the client environment.
2. In a 124×36 tmux PTY wait for current inventory. Select the sole fixture
   service. Request start, then restart, then stop. For each operation,
   wait for the distinct server preview, press Enter without a phrase and
   check that confirmation is still required. Enter the exact server phrase
   and wait for the Core status to become succeeded. Return to fresh Stack.
3. All three actions reached succeeded in both runs. The fixture receipt
   reported passed, complete cleanup, closed ports and removed credentials
   without forced termination. No runtime data or tokens are checked in.

This proves local process lifecycle and Linux terminal interaction. The
hosted builds and tests on other platforms do not establish native interactive
lifecycle evidence there. Rust does not package Go-only workflows.
