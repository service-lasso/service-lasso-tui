# Backlog

TUI #389 / SPEC-389 F1–F5 ports the focused Logs keyboard workflow over admitted snapshots; Core#2153 continuity and #280 host/SSH gates remain separate.

- #364 · Development · Rust Catalog guarded actions · SPEC-364 CA1–CA3 · details in BACKLOG-364.md.

Current state: the TUI is a plain operator/v2 terminal client, released as an
early operator TUI (GA `2026.12.4-e107d21`). Stable releases publish from
`main`; candidates are dispatched from `develop`. Full status, evidence and the
CLI/Service Admin comparison: [`docs/parity-matrix.md`](../../docs/parity-matrix.md).
Parent tracker: #159.

- #369 · SPEC-369 H1–H2 · Prevent shortcut clipping and overlapping controls in Navigation.
- #250 — active: shared ordinary operator shell, SPEC-007 SHELL-1..4 and SPEC-243 NAV-5.

## Done

- #164/#167: removed the native-owner release gate and scoped-release scaffolding.
- #172: candidate workflow uploads to a draft and then publishes.
- #174: removed native-entry/native-owner code, the Core-entry build variant, toolchain overlay, libsepol and stale gate docs.
- #177/#180: stamped `service.json` release asset and lifecycle real-Core E2E.
- #178/#179: Go 1.26.11, `golang.org/x/sys` v0.50.0 and Apache-2.0 LICENSE.
- Operator/v2 only (#78-#82); Stack Monitor, Service Details, Logs, typed Config, Setup, Declared Actions, Updates and Removal forms, pinned-release update (#96-#158).

- #189: read-only managed terminal, confirmed input and resize, and reserved detach (SPEC-189 TER-1 through TER-4, Core #1869).
- #188: default, light and high-contrast themes; `--theme` and metadata-only profile/file key with `NO_COLOR` precedence (SPEC-188 THM-1..4).
- #192: read-only Secrets Broker, catalog list with guarded install (availability, preview, typed confirmation, execute, operation readback) and a session-only local instance picker (SPEC-192 BRK-1..2, CAT-1..4, INS-1..2, E2E-192).
- #208: guarded `service_reload` and retain-data service removal with Core availability/preview/execute/readback, exact typed confirmation, Windows fail-closed reason, Services refresh and real-Core forms E2E (SPEC-208 REM-1..6, REL-1..4, E2E-208; Core #2099/#2101, #2102).

## Open, in priority order

1. Real TUI projection rows and favorite CAS: #159 → SPEC-001 KRT-010, using Core service-lasso#2065.
2. `--version` flag: #183 → SPEC-001 KRT-008 (implemented; PR #194 verifies source and stamped binaries).
3. `?` help overlay and sidebar placeholder clean-up: #184 → SPEC-001 KRT-009.
4. Command palette: #185 → SPEC-185 PAL-1..4.
5. Lifecycle cancel confirmation and real-Core E2E: #186 (KRT-004). Windows ConPTY lane stability: #187 → SPEC-187 CONPTY-1..4.
6. Admin parity #190: Security, MCP, Network, Installed, Routes and Telemetry (SPEC-190 SEC-1..3, ADM-1..3 and TEL-1..3; Core #2096/#2097). Fleet actions and recovery #191 (SPEC-191 FR-TUI-1..5, Core SPEC-2066).
7. Keep the local Core E2E lanes (`docs/local-e2e.md`) green on Windows and macOS; follow Core operator/v2 additions as they ship.

- #243 — active: SPEC-243 NAV-1..6, level-scoped keyboard navigation and regression proof.

- #245 — active: documentation alignment of `docs/serviceadmin-parity-design.md` Section 6 and historical navigation illustrations with SPEC-243 NAV-1..6 and SPEC-185 PAL-1..4.

- #247 — current rendered L1/L2/L3 mockups in `docs/serviceadmin-parity-design.md` Sections 3–4; SPEC-243 NAV-1..5, fixture renderer and return-navigation proof.

- #249 — active: Config L3 field/collection breadcrumb and single truthful Enter hint; SPEC-243 NAV-3/NAV-5.

## Phase 0 navigation blockers

- #255 — active: consistent L2 service header and complete wrapped section keys; SPEC-152 NAV-5 / SPEC-243 NAV-5.
- #254 (parent #253 Phase 0 B1): focused task input and guarded unsent-draft quit → SPEC-254 INPUT-1..3; source reducer proofs, no release authority.
- #256 (parent #253): L1 Activity/Admin peer subviews and safe row context → SPEC-256 SUB-1..3; refines SPEC-243 NAV-1/NAV-5.

- #257 (parent #253 Phase 0 B2): guarded service Reload and L1 Fleet A/Z adjacent action route → SPEC-257 SHORT-1..3.
- #258 (parent #253 Phase 0): scoped pending read navigation → SPEC-243 NAV-7..8; startup/refresh identity and rejection proofs, scratch Core latency PTY proof.

- #259 (parent #253 Phase 0): scoped refresh/footer declarations and compact renderer parity → SPEC-243 NAV-9..11.

- #267 (parent #263 Phase 1c) — active: SPEC-267 LIVE-1..5; scoped visible
  observations, independent scheduling/backoff, safe last-good receipts and
  post-settlement refresh. No release/promotion authority.
- #268 (master #263 Phase 1b) — active: shared typed screen shell, components,
  responsive migration, theme/ASCII and structured rows; SPEC-268 SHELL-1, UI-1,
  THM-1, ROW-1, PROOF-1. Depends on Phase 0; coordinates footer contract with #266.

- #266 (parent #263 Phase 1a) — active: typed scoped binding registry and dispatch, generated footer/help/palette hints; SPEC-266 KEY-1..3.

- #272 (parent #263 Phase 2c) — complete (PR #291, develop `bbb033c`): SPEC-272 LOG-1..5; bounded admitted Logs tail, focused viewer/search, severity and copy. Lossless forward continuation remains Core #2153.
- #270 (parent #263 Phase 2b) — complete: responsive Stack workspace, optional Logs
  dock and service Overview panels; SPEC-270 VIEW-1..4 and PROOF-270. Shared
  navigation integrated after #269 in PR #290; verified closed, Logs owner coordinates with #272.
- #269 (parent #263 Phase 2a) — complete: SPEC-269 KEYS-1..5, PROOF-269;
  section remap, guarded service/runtime shortcuts, Activity and favorite CAS,
  metadata-only keys notice and native source evidence.

- #271 (parent #263 Phase 2d) — complete (PR #292, develop `3077fde`): SPEC-271 CFG-1..2, EDIT-1,
  FILTER-1, TREE-1 and PROOF-271. Config tree, private allowlisted editor,
  scoped fuzzy filters and dependency navigation. Shared presentation composes
  actual #270/#272 integration; real scratch Core/Web proof retained separately.

- #273 Service parity — SPEC-273 §§Access and Secrets, Variables and Overview; active.

- #276 (parent #263 Phase 3e) — complete (PR #293, develop `919f4ef`): SPEC-276 ONB-1..2, PREF-1,
  HELP-1 and PROOF-276. Browser-owned setup, presentation settings and Help.

- #274 (parent #263 Phase 3a) — complete (PR #294, develop `bfaf373`): SPEC-274 SIGNAL-1..2, ROW-1,
  COPY-1 and PROOF-274; scoped fleet tiles and header Inbox without inferred
  socket health, provider health, recovery state or endpoint URLs.

- #296 — active: SPEC-270 DOCK-296; newest visible admitted dock logs and restored wide capacity after #274.

## Parallel Rust port

- #344 — active: SPEC-344 CAT-1, INF-1, ADM-1, NAV-1, LIVE-1, DEMO-1 and PROOF-1..2; Rust lab browse parity with truthful source boundaries.

- #312 — SPEC-312 RST-1..4, opt-in Cargo workspace, read-only Stack integration,
  operational safeguards and automated proof. Dependencies are #313 (Core
  inventory) and #314 (Stack presentation). Their issue-specific backlog
  entries map the individual library requirements.

- #318 — SPEC-318 LIVE-1..4, live Rust navigation, service details, logs,
  Dashboard and dependency Graph. #319 owns operator/v2 admission and #320
  owns graphical projections. Their backlog files map the library requirements.

- #324 — SPEC-324 SHELL-1..4, live Rust operator integration, supported by #325, #326 and #327.

- #332 · SPEC-332 sections 1–3 · Native Rust release packaging and Go compatibility.

- #343 — active: SPEC-343 GRAPH-1, ACTION-1, ACTIVITY-1 and PROOF-1; lab Graph/Activity parity with truthful live projections and guarded previews.
- #343 — SPEC-343 LOGS-1 adds the lab-default scoped Activity Live logs table; #344 owns bounded selected-service admission and default tab.

- #349 — active ordinary E2E fixture isolation, SPEC-349 requirements 1–3.

- #352 · In progress · SPEC-352 §1–5 · Compare the seven Rust workspaces with the terminal lab and correct visual differences.
- #354 · In progress · SPEC-354 §1–3 · Standalone lab Graph topology, simulated measurements and live isolation.
- #357 · Merged 3b0afbc · SPEC-357 SERVICE-1, STACK-1, GRAPH-1, PROOF-1 · Rust lab service workspace panels and admitted live Stack/Graph readings.

- #358 — Merged b063a37 · SPEC-358 CAT-1, INF-1, ADM-1, LIVE-1, PROOF-1; Rust Lab Catalog/Infrastructure/Administration cards and metadata interactions.

#356 merged 80461c9 · SPEC-356 CHART-1, INTERACT-1, HEAT-1, LIVE-1 and PROOF-1.

- #359 · SPEC-359 RL1–RL4 · Integrate all seven Rust Lab workspaces with real Core observations and verify the terminal.

- #365 · SPEC-365-certificates CV1–CV2 · Verify bounded local certificate metadata across Core and Rust Infrastructure.

- #372 · Merged 364d672 · SPEC-372 LAUNCH-1, IDENTITY-1, HELP-1, PROOF-1 · standalone Rust entrypoint; BACKLOG-372.md.

- #373 · Merged b3417c1 · SPEC-373 PROFILE-1, AUTH-1, SESSION-1, PROOF-1–2 · Rust profiles and authenticated remote sessions; BACKLOG-373.md.


- #374 · Active staging · SPEC-374 FORM-1, SERVICE-1, CONFIG-1, ADMIN-1, REVIEW-1, RECOVERY-1, PROOF-1, WIN-STORE-1..5 · MUTATION-PARITY-374.md; Windows production custody and Core #2740 installed keyboard prerequisite.

- #390 · SPEC-390 F4 · Verify four reproduced status-strip disconnects at confirmed PTY exits.

- #397 · In progress · SPEC-397 FRAME-1, PROOF-1 · bounded offline Lab frame arrival; BACKLOG-397.md.
- #351 — active ordinary Logs gesture readiness, SPEC-351 G1–G3.


- #399 · Development · SPEC-399 S1–S3 · exact seed-step failure attribution; Windows job161402514360 retained.
- #405 · Development · SPEC-405 S1–S3 · Align Trust API contracts and preserve approval identity binding.

- #407 — SPEC-407 R1–R3: retain and independently validate development-only native TUI candidates; integrated #384/#387 remains separate.
