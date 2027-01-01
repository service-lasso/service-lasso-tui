# Project intent

TUI #389 / SPEC-389 F1–F5 ports the focused Logs keyboard workflow over admitted snapshots; Core#2153 continuity and #280 host/SSH gates remain separate.

Rust Catalog #364 adds Core-owned approved-package install, exact-release registration, and update check/download/install under SPEC-364 CA1–CA3. Core admission, confirmation and durable result remain authoritative.

Service Lasso TUI gives operators a fast, keyboard-first terminal view of a
Service Lasso runtime: see services and their state, inspect config, logs and
history, and run install/config/start/stop/restart through Core's durable
operation contract.

- One provider archive per platform with a Go entrypoint and verified native Rust operator (#332).
- Speaks only Core's operator/v2 API; Core owns authorization.
- Never stores credentials.
- Keep help controls readable and actionable at 80×24 and larger (SPEC-369 H1–H2).
- Ships as a release-native `@tui` provider that Core launches on demand.

TUI #186 adds explicit confirmation and real Core readback and audit evidence
for terminal cancellation under KRT-004.

Operator parity #159 uses Core #2065 source-backed operator/v2 projections and
proves each page and the scoped favorite CAS in ordinary terminal E2E.

Operator parity #159 uses an explicit fresh Core GET and complete redraw to
verify the same favorite state in Windows ConPTY and POSIX terminal proof.

TUI #191 adds Core-owned fleet lifecycle and service recovery to the terminal
operator, including explicit confirmation and durable readback.

TUI #189 adds a read-only managed terminal attachment from Service Details.
Terminal input and process resize require an explicit Core confirmation scoped
to that attachment under SPEC-189 TER-1 through TER-4.

The Security screen in TUI #190 presents Core's read-only runtime policy,
current actor grants and security catalogue under SPEC-190 SEC-1 through SEC-3.

TUI #192 adds a read-only Secrets Broker inventory (never a secret value), a
guarded catalog install flow (availability, preview, typed confirmation,
execute, durable operation readback) and a session-only local instance picker
under SPEC-192 BRK-1..2, CAT-1..4, INS-1..2 and E2E-192.

TUI #344 matches the Rust lab Catalog, Infrastructure and Administration layouts
while preserving admitted live data, explicit unavailable sources and existing
operation custody (SPEC-344 CAT-1, INF-1, ADM-1, LIVE-1 and DEMO-1).

TUI #243 scopes navigation to the current level, preserving operator task access under SPEC-243 NAV-1..6.

TUI #267 makes admitted visible observations live with scoped last-good data,
independent of durable operation polling, under SPEC-267 LIVE-1..5.
TUI #268 unifies operator presentation through a shared responsive screen shell
and semantic components while retaining runtime admission, actor and custody
contracts (SPEC-268).

TUI #266 centralizes scoped keyboard dispatch and accessible key hints under SPEC-266 KEY-1..3, preserving guarded operation owners.

Phase 2c #272 makes admitted service logs a bounded live viewport with focused
search and explicit continuity limits under Core's operator/v2 read contract.
TUI #270 adds the responsive Stack workspace and admitted service Overview
panels under SPEC-270 VIEW-1..4, preserving scoped navigation and Core custody.
TUI #269 makes service and runtime actions reachable through scoped shortcuts
and Core's existing preview, confirmation and durable result flow (SPEC-269).

TUI #271 adds typed grouped configuration, a private allowlisted external editor,
scoped list search and admitted dependency navigation under SPEC-271, preserving
Core-owned preview, confirmation, execution and durable readback.

TUI #276 adds browser-owned first-run discovery, metadata-only scoped settings,
and searchable generated Help under SPEC-276 ONB-1..2, PREF-1, HELP-1, PROOF-276.

TUI #274 adds scoped Stack fleet signals, update metadata, favorites and live
visible Inbox observation under SPEC-274, explicitly withholding unreported
listening sockets, provider health, recovery state and endpoint URLs.

TUI #273 adds service-scoped Access and secret-reference metadata, with shared
Variables presentation and refused copy when Core reports no public value
(SPEC-273). Runtime effective permissions remain distinct from service grants;
missing process/mapping/global-variable projections and real upstream inventory
failures stay explicit and tracked. Admin Variables placement belongs to #277.

TUI #296 restores the recent Stack Logs dock latest-line witness and wide capacity under SPEC-270 DOCK-296.

The #312 Rust port starts as an opt-in, read-only Stack client alongside
the shipped Go TUI. SPEC-312 RST-1 through RST-4 define this boundary.
Core remains authoritative. Rust is excluded from release assets.

SPEC-318 adds four live operator views to the opt-in Rust client without
changing Go delivery or giving Rust any mutation capability.

SPEC-324 extends Rust into a live local operator with reviewed lifecycle actions and seven workspaces. Go packaging remains unchanged.

SPEC-343 matches Rust Graph and Activity presentation to the sibling lab while
preserving authoritative records, explicit missing telemetry and existing guarded
service actions. Offline visual fixtures never become live source data.
SPEC-343 LOGS-1 adds a pure bounded selected-service Activity log presentation;
Core remains the source of timestamps, streams, messages and access authority.

TUI #342 matches sibling Rust lab Stack and shared navigation chrome under SPEC-342 STACK-1..2, CHROME-1 and PROOF-1, preserving live Core truth and guarded actions.

TUI #357 brings Rust lab service workspace density and selectable metadata into
production, and consistently presents admitted Stack/Graph readings under SPEC-357.
TUI #358 adopts the Rust Lab Catalog card grid, Infrastructure cards and Administration contextual tables using admitted Core metadata (SPEC-358).

TUI #356 restores the Rust Lab Dashboard charts, observed heatmaps and scoped
comparison/visual thresholds under SPEC-356 while retaining Core truth.

TUI #359 integrates the standalone Rust Lab across all seven production workspaces.
Live measurements and operator state come from the selected Core. Service actions
retain the server preview, confirmation and receipt checks. Offline examples
remain separate and are never used to fill missing live data.

### #365 · Certificate validity
Track public local provider validity in Infrastructure under SPEC-365-certificates CV1–CV2.

TUI #372 gives the native Rust operator standalone help/version and explicit local launcher compatibility under SPEC-372, preserving Go packaging until the migration gates close.

TUI #373 ports metadata-only profiles, verified TLS and in-memory OAuth bearer sessions under SPEC-373; credentials stay out of profile files and logout retires local sessions only.

TUI #374 stages remaining native configuration, service and administration mutation parity under SPEC-374 and MUTATION-PARITY-374; browser-only secret/policy writes and #375 terminals remain separate. WIN-STORE-1..5 governs native Windows durable ownership and the installed keyboard prerequisite for Core #2740.

#380 under #376 covers Rust-only candidate archives per SPEC-380 A1–A2. No public selection change.

#390 checks installed terminal fixture integrity under SPEC-390 F1–F2.

- #390 · SPEC-390 F4 · Verify four reproduced status-strip disconnects at confirmed PTY exits.

#383 · SPEC-383 V1–V2 covers complete secondary workspace styles against the Rust Lab.

#395 / SPEC-395 P1–P3 owns the ordinary Go-focused Logs pause proof regression
blocking #384. Diagnose timing/final geometry and preserve row/no-new-read checks;
no Rust adoption or release claim follows.

TUI #397 makes offline Lab comparisons wait for complete post-input repaints
with bounded failure under SPEC-397 FRAME-1 and PROOF-1.

#351 / SPEC-351 G1–G3 synchronizes the ordinary Logs viewer gesture with the
current enabled action and retains redacted Logs failure diagnostics.

TUI #399 / SPEC-399 S1–S3 adds closed ordinary config-history seed attribution; no runtime or release change.

Trust approval and certificate views follow SPEC-405, including explicit consent
and identity-bound mutation results.
#407 / SPEC-407 R1–R3 retains independently verifiable six-host native TUI
development candidates while preserving distinct product and builder identities.
