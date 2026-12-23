# SPEC-342 · Stack and shared lab chrome

Active · TUI #342, related #341. Source reference: sibling lasso-lab-rust
Stack and shared ui chrome; Core remains the only live authority.

- STACK-1: Match the lab’s dense, single-line service rows, bounded selected
  row fill, compact column headings and persistent selected-service inspector.
  Use actual admitted inventory/runtime values. CPU, memory, host, ports,
  dependency and chart values remain unavailable unless the existing DTO supplies
  them; do not copy simulated lab values into live mode.
- STACK-2: Preserve service selection, filtering, sorting, pinning, inspector
  scroll/focus, real log dock, details and existing guarded operator actions.
  Recompute mouse hit geometry on every render and resize.
- CHROME-1: Match shared lab navigation density, header/status rows and footer
  hierarchy while retaining supported tabs, endpoint/observation status, stale
  errors, pause, help, refresh, quit and existing action paths. Dashboard owns
  its contextual footer; do not overlay or duplicate its controls.
- PROOF-1: Compare lab/product visuals at 80×24,120×36 and240×52 with clearly
  labeled simulated comparison data. Exercise geometry, keyboard, missing/stale
  live data and terminal restoration. Distinguish visual fixture evidence from
  real Core parity and hosted gates. No release/deployment or live host edits.

Owned files: lasso-ui/src/render.rs, lasso-tui/src/app.rs chrome and help,
Stack/chrome tests and scoped proof fixtures. Parent owns Dashboard rendering,
shared visual tests and Dashboard terminal scenarios. Existing API requests and
guarded action contracts remain authoritative.
