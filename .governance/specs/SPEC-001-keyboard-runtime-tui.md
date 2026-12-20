# SPEC-001: Keyboard runtime TUI

Keyboard navigation clauses (KRT-002/KRT-009 or PAL-1/PAL-2) are refined and superseded where conflicting by active [SPEC-243 NAV-1..5](SPEC-243-level-navigation.md). Standalone global keys apply during tasks; use Ctrl+V quote or bracketed paste for literal reserved runes.

The Service Lasso TUI is a keyboard-first terminal operator client for Core's
operator/v2 runtime API. It is a single Go binary (`cmd/service-lasso-tui`,
Bubble Tea) launched on demand with an attached terminal; it is not a Core
managed service and is never autostarted.

## Requirements

- KRT-001 Connection: `--api`, `--connect`, `--connections`, `--profile` and
  `--token-env` select the target. Credentials come from the environment or the
  interactive login and are never written to disk, argv, logs or the screen.
  Token-bearing non-loopback HTTP is refused; remote durable operations require
  an explicit `oauth-bearer` profile with the read and lifecycle-write scopes.
- KRT-002 Navigation: `j`/`k`/arrows select, `Enter` opens details, `r`
  refreshes, `?` shows help, `Esc` returns, `p` switches profile, `q` quits.
- KRT-003 Reads: overview, detail, graph, variables/endpoints, config, setup,
  declared actions, updates, health, history, inbox, queue, audit, logs and
  metadata use Core's typed, paged operator/v2 DTOs. Untrusted text is escaped
  at the terminal boundary.
- KRT-004 Lifecycle: install/config/start/stop/restart ask Core for
  availability and a server-issued preview, require a visible `y`
  confirmation, send one frozen idempotent request and follow the durable
  operation readback without replay. Cancel is offered only when Core
  advertises it.
- KRT-005 Rendering: resize, narrow layouts and `NO_COLOR` are supported on
  Linux, Windows (ConPTY) and macOS terminals.
- KRT-006 Exit status: bad input exits 2, an unreachable Core exits 1, a
  normal quit exits 0.
- KRT-007 Distribution: CI runs `go test ./...` on Linux, Windows and macOS.
  Every push to `main` publishes a stable release (marked Latest) with
  win32-amd64, linux-amd64/arm64 and darwin-amd64/arm64 archives,
  `SHA256SUMS.txt` and `service.json`.

- KRT-008 Version (#183): `--version` prints `<release> <full commit>` and
  exits 0 before connection resolution or terminal startup. Unstamped source
  builds (`go run`) print `dev`. Stable and candidate release builds inject
  both values via linker flags; matching-host CI smokes the stamped executable
  without a terminal and verifies the exact output.

- KRT-004 cancellation proof (#186): `c` opens a confirmation only for an
  eligible server-advertised operation. `y` confirms that same operation and
  Esc dismisses. An ordinary terminal E2E uses the real Core durable operation
  and audit APIs to verify requested and too-late cancellation and refusal
  without a cancel request when Core does not advertise support.

- KRT-009 Help (#184): in read navigation, `?` opens a modal keymap for
  the current view and focus; Esc closes without changing the selection, draft
  or operation. Modal keys cannot navigate or dispatch mutations. Literal
  editor/search input retains `?` as text. Footers advertise actual shortcuts;
  sidebar labels name real journeys, with unsupported placeholders removed.
  Reducer tests and ordinary real-Core terminal E2E open and close help.

- KRT-010 Real operator reads (#159, Core #2065): opt into discovery's scoped
  metadata compare-and-swap without granting other mutation capabilities.
  Decode Core's closed variable resolution vocabulary without rendering values.
  Run the terminal E2E against an exact Core develop revision whose real v2
  graph, variables, endpoints, health history, history, inbox, queue and audit
  routes return and render fixture-backed rows. Confirm a favorite change in
  the terminal and verify it through API readback and a fresh screen load.

KRT-159F (#159): After the favorite PATCH round trip, the real Windows and
POSIX terminal suite must verify a fresh Core GET and a complete rendered
updated favorite row. The proof begins each wait after the corresponding
input, forces a full redraw when the row is already rendered, and preserves
zero PATCH before confirmation and exactly one PATCH after it. Closed step
names identify any failing wait without publishing raw terminal data.

KRT-159F also budgets the isolated Core fixture for all sequential terminal
modes and one allowance for setup and cleanup, within its ten-minute maximum.
Individual terminal and readiness waits remain bounded. Publish only the
closed fixture-deadline reason if the controller expires.
