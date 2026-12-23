# SPEC-344 — Rust lab browse workspace parity

Active Development; TUI #344 under #341. Reference is the sibling
`lasso-lab-rust` source (`routes.rs`, `cards.rs`, `infra.rs`, `operations.rs`,
`icons.rs`) and its Catalog/Infrastructure/Administration previews. Existing
Core operator/v2 admission and operation custody remain authoritative.

## Presentation and navigation

- CAT-1: Catalog uses the lab's full-width responsive card grid, distinct portable
  pixel icons, selected-card outline, purpose/version/state and a truthful details
  affordance. Preserve the complete admitted row/identity and service drill-in.
  Provide Browse, Installed, Available updates, Register and Sources subtabs with
  the reference case-sensitive B/I/U/R/S shortcuts, filter, row/grid paging and
  optional selected-package details rather than a permanently narrow grid.
- INF-1: Infrastructure exposes Network, Routes, Ports, Storage, Certificates and
  Telemetry (N/R/P/S/C/T). Match the lab's single scrolling left column of horizontal
  cards and persistent right inspector. Show only actual admitted endpoint,
  allocation, route and telemetry fields. Never turn allocated ports into listening
  sockets or invent CPU, memory, host traffic, request rates, storage or certificates.
- ADM-1: Administration exposes Runtime, Instances, Security, Access control,
  Secrets Broker, MCP, Automatic startup and Diagnostics (R/I/S/A/B/M/U/D).
  Use the reference's purpose-specific aligned summaries and selected-record
  inspector, with complete wrapped admitted metadata and stable selection.
- NAV-1: All subtabs remain reachable at 80×24, 120×36, 158×46 and 240×64. Overflow
  navigation keeps the selected tab visible. Keyboard, wheel and pointer hits
  select the same actual row; filter focus precedes navigation. Resize and empty
  data must not divide by zero, underflow, panic or retain stale hit rectangles.
  Preserve current Core operation confirmations, durable readback and error paths.

## Data and integration boundary

- LIVE-1: Existing admitted Collection reads remain unchanged. A typed browse
  query selects a known collection or an explicit unavailable view; a missing
  read contract performs no guessed HTTP request and never substitutes another
  collection or a fixture. Unavailable views remain navigable and explain the
  missing source. Runtime/client projection gaps remain tracked by #341 and Core
  source work; visual layout is not evidence of an implemented data source.
- DEMO-1: Reference-shaped examples are isolated to explicit `--demo` loading.
  A live transport failure cannot select them. Demo presentation comparisons do
  not establish real Core measurements or successful operator effects.
- OWN-1: #344 owns browse state/layout, icons and new browse modules/tests.
  Coordinate the single app query arm and source/fixture delegation with their
  owners. #343 supplies Activity rendering through the agreed pure-render seam;
  retain current Activity behavior until its reviewed module is integrated.

## Proof and delivery

- PROOF-1: Buffer/layout tests cover every owned tab at compact/normal/wide sizes,
  long and hostile text, empty/filter cases, selection after refresh, paging,
  pointer hit identity and truthful unavailable/live states. Verify formatting,
  focused/full Rust tests, strict Clippy and compiled terminal behavior.
- PROOF-2: Capture the compiled client and sibling lab at matching terminal sizes
  and compare Catalog, Infrastructure and Administration visuals. Keep explicit
  demo previews separate from generated live-API fixtures. Exercise resize,
  keyboard navigation, read denial and existing action/terminal restoration
  regressions. No user services, credentials or live mutations.
- DELIVERY-1: Signed immediate pushes, distinct review, normal eligible develop PR
  integration, exact postmerge verification, issue/board closure and owned worktree
  cleanup precede completion. No publication, deployment or release authority.

Runtime admission uses the existing authenticated services inventory and workspace stack-runtime projection for Core uptime, service count and active operations. Absent optional measurements remain explicitly unreported; host CPU/memory are not inferred.

## Activity default integration (ACT-1)

Tab 4 opens the lab's Live logs view. Read one bounded combined log snapshot for the already selected service, otherwise the first actually running admitted service. Label the service scope accurately, preserve an empty selected-service snapshot distinctly from no running service, and propagate denials without fallback or fan-out. Display only actual time, stream, message and truncation metadata; stderr is not inferred severity. Inbox remains available with I. The separate reviewed log renderer owns presentation only; Browse owns navigation and read admission.

Proof: actual authenticated selected-service read and denied/no-running cases, no fan-out or guessed endpoints, preserved Inbox navigation, resize/filter and credential-redaction checks. This integrates existing admitted logs; it does not create a global log aggregation capability.
