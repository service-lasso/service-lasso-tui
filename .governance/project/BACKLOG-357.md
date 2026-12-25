# #357 · Rust lab Stack, Service and Graph

SPEC-357 SERVICE-1, STACK-1, GRAPH-1 and PROOF-1 implemented on the issue branch.

- Service: six lab groups and 23 named sections; current Detail metadata projects
  Summary, Health, Dependencies, Endpoints, Metadata, Lifecycle, Service actions,
  Variables, Setup, Updates and Release information. Opened Logs, Metrics,
  Health history and Operation history request their existing admitted Core APIs.
  Other sections explicitly identify missing admitted projections. No secret
  values or fabricated package/settings/runtime state are introduced.
- Stack detailed inspector shares the admitted CPU and memory readings. Column
  headers toggle ascending/descending service/status/port/CPU/memory/uptime order;
  missing observations sort last, and o follows the lab CPU/memory/uptime/name/
  default cycle. Totals sum visible admitted running rows. The inspector divider
  supports bounded pointer dragging. Host-owned marking and context requests
  use exact service IDs and never execute operations in the presentation library.
- Graph live observations remain separate from presence and are revoked by load.
  Added host-owned focused draw/tab APIs, actual wire motion with a still mode,
  Connections and Warnings overlays with keyboard and pointer selection.
- Proofs: cargo fmt --all --check; cargo test --locked --workspace;
  cargo clippy --locked --workspace --all-targets -- -D warnings;
  cargo build --locked --workspace; python3 rust/tests/terminal.py BINARY.
  Environment: CARGO_TARGET_DIR=/tmp/lasso-tui-357-target,
  CARGO_PROFILE_DEV_DEBUG=0, CARGO_INCREMENTAL=0. All passed locally.
- Terminal backend fixtures cover all service sections at 80x24, 128x40,
  240x55, exact row pointer selection, empty admitted sources, scoped keys,
  opened-source queries, stale response rejection and denial cache revocation.
  Graph tests cover snapshot isolation, modal selection and moving/still frames.
- These are source/controlled-HTTP and terminal presentation proofs. Production
  Core execution, platform-native release qualification and deployment are not
  claimed. Coordinator owns cross-issue resource/API integration proof.
