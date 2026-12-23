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

- STACK-3: Show Services, Favourites, Service groups, Bulk operations and
  Variables with keyboard and pointer routes. Favourites are explicitly local
  session pins. Variables use the existing selected-service redacted metadata.
  Group inventory, global variable inventory and bulk fleet dispatch remain
  explicitly unsupported where no admitted Rust contract exists; never infer
  those capabilities or synthesize group records or batch mutations.
- PORT-1: Read Core’s existing Network collection through a shared helper.
  Select only allocated records with a service and a parsed nonzero u16 port,
  first per service. Authentication failure revokes the read; other optional
  failures return an empty map, clearing previous ports. A port allocation is
  not proof of a listening socket.

Additional approved files: lasso-ui/src/lib.rs Stack state, new ports.rs and
its narrow source/main/fixture/Stack-receive wiring. Coordinate Browse arms
with #344; parent can reuse ports helper for Dashboard integration.

- CHROME-2: One shared lab-style status row across all seven top-level tabs.
  Show the actual endpoint, right-aligned UTC time and refresh/pause state.
  Health counts come only from the active admitted inventory snapshot; clear
  them on navigation, source failure and non-inventory responses. Preserve
  current loading, stale, partial and authentication/error cues without carrying
  health counts from another view or labeling unavailable health as healthy.

- CHROME-3: Measure status count text against available columns. If complete
  labeled counts do not fit, use complete compact glyph+number counts, reducing
  endpoint space as needed. Never cut through a count or its label. Prove this
  at 80 and100 columns, including multi-digit stopped/unrated observations.
