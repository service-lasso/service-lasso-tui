# SPEC-324 · Working Rust operator

Active for #324, extending the opt-in Rust client alongside Go. Dependencies
are #325 lifecycle transport, #326 graphical views and #327 connection.

- SHELL-1. Connect through loopback operator discovery and context. Honor Core's
  local read policy, allow explicit credentials, never forward them across
  target changes, mask login and expose retry and connection setup. No live
  failure may load fixtures. Invalidate session data when changing targets.
- SHELL-2. Deliver a keyboard and mouse shell for Stack, Dashboard, Graph,
  Activity, Catalog, Infrastructure and Administration. Keep scoped details
  and logs. Add selected-service log dock, runtime columns, observed charts,
  interactive topology, catalog cards, endpoint and route rows and inspectors.
  Use paged public operator projections only and surface unavailable state.
- SHELL-3. Start, stop and restart use Core preview, reviewed target/effects,
  exact typed confirmation, single submission and durable operation status.
  Bind to session identity. No blind retries. Keep failures and uncertain
  submission visible. No demo mutations, arbitrary shell or host control.
- SHELL-4. Exercise keyboard/mouse, resizing, missing and denied states, reads
  against real local Core, and guarded lifecycle against isolated Core only.
  Run strict formatting/lint, tests, optimized build, Go regressions, CI and
  postmerge verification. Preserve Go packaging. No release.
