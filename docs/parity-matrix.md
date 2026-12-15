# Parity matrix: TUI, CLI, Service Admin and Core

Historical GA baseline reviewed 2026-12-05 (Australia/Melbourne): TUI `2026.12.4-e107d21`
(GA), CLI `2026.12.4-5ecd827` (GA), Core `2026.12.4-3362a42` (GA) and
`lasso-serviceadmin` `1.0.0-rc.1` (`develop` dd4aa4b). Parent tracker: #159.
Earlier development checkpoint (2026-12-06): TUI `23172ea0762e9f322948e0f5ff2b0617c13e9bf1`
and CLI `d49b201d0491a1353496c30ed9bffc638fe0228c`; exact CLI
[CI 47543172378](https://github.com/service-lasso/service-lasso-cli/actions/runs/47543172378)
passed. These source references are retained as verification history.

## Published GA receipts

- TUI [2026.12.5-f1e17ad](https://github.com/service-lasso/service-lasso-tui/releases/tag/2026.12.5-f1e17ad),
  source `f1e17ad6e5e3eb34c573da195bce424efe462b2b`, from
  [promotion #202](https://github.com/service-lasso/service-lasso-tui/pull/202) and
  [stable run 47544680608](https://github.com/service-lasso/service-lasso-tui/actions/runs/47544680608).
- CLI [2026.12.5-dff18f1](https://github.com/service-lasso/service-lasso-cli/releases/tag/2026.12.5-dff18f1),
  source `dff18f14ce3e55dca8d038fdf50c6a922e4c9277`, from
  [promotion #103](https://github.com/service-lasso/service-lasso-cli/pull/103) and
  [release run 47544223859](https://github.com/service-lasso/service-lasso-cli/actions/runs/47544223859).
- Core [2026.12.5-1f8a6d0](https://github.com/service-lasso/service-lasso/releases/tag/2026.12.5-1f8a6d0),
  source `1f8a6d0638cd74a462edb52b550dcf6003a350f2`, from protected
  [promotion #2086](https://github.com/service-lasso/service-lasso/pull/2086) and
  [stable run 47560666533](https://github.com/service-lasso/service-lasso/actions/runs/47560666533),
  which passed `release:verify` and signed provenance.

All three are published, non-prerelease, immutable GA releases marked Latest.
For the CLI and TUI, downloaded archive checksums and GitHub asset digests were
verified. Core's receipt here records confirmed publication and pipeline evidence.
The extracted Linux TUI reports its exact version and full source commit without
Core or a terminal; CLI native, extracted portable and package manifest versions
all agree. The TUI remains an early operator client: the Phase 5 gaps below and
parent #159 stay open.

This is the single place to see what each client can do against Core. It
supersedes the "nothing is implemented" banner in
[`serviceadmin-parity-design.md`](serviceadmin-parity-design.md), which stays
the design reference (screen map, mockups, keymap).

**Legend:** Done = shipped and exercised against a real Core or covered by tests ·
Partial = shipped with limitations · Missing = not built · n/a = not meant for
that client. Source-built E2E results retain their exact Core revision and are
separate from published-asset identity verification.

## Operator read evidence

The retained source-built acceptance run uses Core
`b637eee9491b97f968c0c1d76e572b8a783632ba`, which supplies records for Graph,
Variables, Endpoints, Health History, History, Inbox, Queue and Audit. The
ordinary terminal suite opens each view, reads through the real Core router,
and observes a rendered row. It also makes one confirmed favorite change and
verifies it by reading the API and refreshing the screen. [Core #2065](https://github.com/service-lasso/service-lasso/issues/2065) and [TUI #159](https://github.com/service-lasso/service-lasso-tui/issues/159).

Both published clients read the same metadata-only file via `--connections` or
`SERVICE_LASSO_CONNECTIONS_CONFIG`, and select a profile via `--profile` or
`SERVICE_LASSO_API_PROFILE`. Profiles name credential environment variables;
neither client writes credentials into the shared file. CLI #95 uses it read-only.

## Matrix

### Connection and identity

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Choose a runtime (URL, profile) | Done (proxy to one Core) | Done: `--api`, `--profile`, `--connections`, `--connect`, `p` selector | Done: `--core-url`, named `connection`, `config`; shared TUI profiles | `/api/health`, `/api/operator/v2/discovery` | TUI `docs/capability-matrix.md` TUI-CONNECTION-001..006; CLI README shared-profile contract; CLI [#95](https://github.com/service-lasso/service-lasso-cli/issues/95) |
| Authenticate (local token, OAuth bearer) | Done (sign-in, first-run) | Done: local-admin token env, masked login, `oauth-bearer` profiles | Done: `SERVICE_LASSO_CORE_TOKEN` env; shared-profile credential env and auth mode, never saved | `x-service-lasso-admin-token`, Bearer | `internal/api/admission.go`, `internal/api/connections.go`; CLI `src/core-client.ts` |
| First-run setup / break-glass | Done | Browser-only setup; public policy notice and automatic resume | n/a | Public GET `/api/runtime/security`, `/api/setup/status` | SPEC-276: no TUI credential reveal, bootstrap or acknowledgement. Explicit validated Service Admin origin only; Core does not project its address. |
| Show client version | Done | Done: `--version` and exact release version/commit stamping | Done: native and extracted portable versions agree; release workflows stamp the exact version | n/a | TUI [#183](https://github.com/service-lasso/service-lasso-tui/issues/183); CLI [#94](https://github.com/service-lasso/service-lasso-cli/issues/94) |
| Local multi-instance picker | Partial | Develop: read-only local instance list; a non-null loopback endpoint switches only to an already-configured profile with the same normalised origin and uses that profile's own credential, without saving a token or origin | Partial (named connections) | v2 `instances` over the host registry | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |

### Reads

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Fleet dashboard / Stack Monitor | Done | Done: themed Stack, check charts, uptime, restarts, incidents | Partial: bounded `operator stack-runtime` and `health-samples` reads; no interactive monitor | v2 `stack-runtime`, `health-check-samples` | `internal/app/operator_home.go`, `operator_checks.go`; PRs #113-#144; Core #1973 |
| Service list, filter, paging, favorites filter | Done | Done (`f`, `n`, `F`) | Done: `operator services`, `service list` | v2 `services` | `operator_filters.go`, `operator_pages.go`; CLI `src/index.ts` |
| Service detail | Done | Done | Done: `operator detail` | v2 `services/{id}` | `operator_service_details_view.go`, SPEC-152 |
| Dependency graph | Done | Done; source E2E shows a declared edge | Done: `operator graph`, bounded groups and cursor | v2 `graph` | Core #2065, TUI #159 |
| Service variables and endpoints | Done | Done; source E2E shows resolution and endpoint rows | Missing | v2 `variables`, `endpoints` | Core #2065, TUI #159 |
| Health and health history | Done | Done; check samples and source E2E transition history | Partial: `operator health-samples`; health history remains follow-up | v2 `health-check-samples`, `health-history` | Core #2065, TUI #159 |
| History | Done | Done; source E2E renders history rows | Missing; follow-up | v2 `history` | Core #2065, TUI #159 |
| Inbox, queue, audit | Done | Done; source E2E renders rows from each route. Develop: inbox mark-read/visibility and queue acknowledge/defer as reviewed projection-CAS writes (Core #2128, TUI #233); queue plan execute with a bound preview and typed phrase (Core #2133, TUI #236) | Done: bounded `operator inbox`, `queue`, `audit` reads with filters and cursors | v2 `inbox`, `queue`, `audit` | Core #2065, TUI #159; CLI #93 |
| Logs: read, search, stream | Done | Done (`l`, `/`, `f`, `n`) | Partial: bounded `operator logs` pages, search, stream selection and cursor; no continuous tail | v2 `logs` (real, `service:diagnose`) | `operator_logs_view.go`, `operator_log_search.go`, `docs/operator-log-search.md`; CLI [#93](https://github.com/service-lasso/service-lasso-cli/issues/93) |
| Telemetry, metrics | Done | Read-only runtime exporter status, request counters and status/latency buckets; Stack tiles retained | Missing | v2 `telemetry`; v1 `/api/telemetry`, `/api/metrics` | Admin E2E covers exporter, summary, status and latency rows. TUI [#190](https://github.com/service-lasso/service-lasso-tui/issues/190); Core #1973/#2097 |
| Security | Done | Read-only policy, current actor grants and permission catalogue | Missing | v2 `security` | Admin E2E covers rows, continuation, actor binding and denied reads. TUI #190, Core #2096 |
| MCP | Done | Read-only operating status and capability inventory | Missing | v2 `mcp` | Admin E2E covers transport status and a real tool row. TUI #190, Core #2096 |
| Network | Done | Read-only endpoint configuration and observed allocation | Missing | v2 `network` | Admin E2E covers a declared network endpoint. TUI #190, Core #2096 |
| Installed | Done | Read-only discovered services, lifecycle flags and versions when reported | Missing | v2 `installed` | Admin E2E covers a declared service and its installation state. TUI #190, Core #2096 |
| Routes | Done | Read-only route provider, state and generated proxy intent | Missing | v2 `routes` | Admin E2E covers an endpoint and Traefik route intent. TUI #190, Core #2096 |
| Secrets Broker inventory | Done | Read-only references grouped by provider and namespace with consuming services; never a value, hash or prefix | Missing | v2 `secrets-broker` | TUI unit tests cover closed rows, private-field rejection, paging and failures; admin E2E covers rows or a real source-unavailable state. TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |
| Catalog packages and install | Done | Develop: list packages with installed state; guarded install reads availability, previews release/source/target/archive SHA-256, requires the typed phrase, executes once and tracks the operation, then refreshes Catalog and Installed | Missing | v2 `catalog`, `catalog/{id}/install/{availability,preview,execute}`, `operations/{id}` | TUI unit tests cover decline-without-execute, success, failure and private-field rejection. The shipped E2E installs from the owned offline fixture catalog (decline, typed phrase, one execute, installed readback; TUI #236). TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |
| Local instance list | Done | Read-only list of local instances; only rows whose loopback origin matches an already-configured profile are selectable, and others stay visible but unselectable with the missing-profile reason | Missing | v2 `instances` | TUI unit tests cover closed rows, null/private rejection, paging, configured-profile switching and missing-profile refusal. Admin E2E covers the live row. TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |
| Favorites / layout metadata | Done | Done; source E2E confirms favorite and reads it back | Missing | v2 `meta`, scoped CAS through discovery | `docs/operator-metadata.md`; Core #2065, TUI #159 |

### Lifecycle and guarded writes

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Install, config, start, stop, restart | Done (direct routes) | Done: availability, preview, `y` confirm, execute, readback | Done: `operator availability`, `preview`, `execute`, `operation`; `operator run --confirm` composes the guarded flow | v2 lifecycle (durable) | TUI `scripts/local-e2e-lifecycle.mjs` (Linux, Windows ConPTY, macOS); CLI `tests/real-core-durable-acceptance.test.js`. Ergonomics: CLI [#92](https://github.com/service-lasso/service-lasso-cli/issues/92) |
| Operation readback after reconnect, no replay | n/a | Done | Done (`operator operation`) | v2 `operations/{id}` | TUI `operator_restore.go`; CLI README |
| Bounded wait on an operation | n/a | Done (polls readback) | Done with `execute --wait` and `run --confirm --wait` | v2 readback | CLI [#92](https://github.com/service-lasso/service-lasso-cli/issues/92) |
| Cancel | n/a | Done: `c` opens confirmation for advertised cancellation. Real Core E2E passed. | Done (`operator cancel`, `too_late` verified) | v2 `operations/{id}/cancel` | TUI [#186](https://github.com/service-lasso/service-lasso-tui/issues/186) |
| Reload | Done | Develop: `L` selects the guarded `service_reload` lifecycle row. Availability requires a declared `actions.reload` and a running service; preview, exact typed phrase, one execute and durable readback are shared with the other lifecycle actions. | Missing | v2 lifecycle `service_reload` (preview/execute/readback) | TUI [#208](https://github.com/service-lasso/service-lasso-tui/issues/208); Core #2101. Real-Core forms E2E writes a reload marker. |
| Start all / stop all | Done | Develop: `A` and `Z` open the Fleet action. Core previews the ordered targets and requires explicit confirmation. The TUI tracks the committed operation by its exact ID. | Missing | v2 `runtime/availability`, `runtime/preview`, `runtime/execute` | TUI [#191](https://github.com/service-lasso/service-lasso-tui/issues/191) |
| Config edit | Done (Monaco, backups, drift) | Develop: typed scalar fields apply through `config-preview` and the typed `config_patch` phrase; Core saves a backup and refuses drift (Core #2128, TUI #233). History restore is shared with #2127. Partial: no `$EDITOR` | Partial (`service_configure` via preview/execute); `operator forms <id> config` reads the form | v2 `config-form` | `operator_config_batch.go`, issue #157/#158 |
| Setup steps | Done | Done (typed form, E2E marker file) | Partial: `operator forms <id> setup` read-only; guided execution remains follow-up | v2 `setup-form` | `scripts/local-e2e-forms.mjs` |
| Declared actions | Done | Develop: payload-free declared actions run through preview, the typed `declared_action_run` phrase and durable readback (Core #2128, TUI #233); payload actions remain inspection-only | Partial: `operator forms <id> action` read-only; typed form execution remains follow-up | v2 `action-form` | `docs/declared-action-inspection.md` |
| Updates: check, download, install | Done | Done (forms, pinned-release check and install) | Partial (`update_check`, `update_download`); `operator forms <id> update` read-only | v2 `update-form`, pinned-release | `operator_pinned_release.go`, PRs #150, #154 |
| Removal | Done | Develop: `d` opens the removal form. Availability is required first; preview shows Core's targets/effects, the operator types the exact Core phrase (Esc declines without execute), one execute is polled durably and Services is refreshed. Unavailable reasons, including Windows `platform_unsupported`, are shown and never execute. | Partial: `operator forms <id> removal` read-only; removal execution remains follow-up | v2 `removal-form`, `preview`, `execute`, `operations/{id}`; Core #1543/#2099 | TUI [#208](https://github.com/service-lasso/service-lasso-tui/issues/208); `local-e2e-forms.mjs` removes a disposable fixture on POSIX and checks the Windows refusal. |
| Recovery, doctor, restart preflight | Done | Develop: `R` opens the selected service’s redacted history. Doctor uses the guarded service preview and durable readback. Restart continues to use Core’s existing service restart preflight. | Missing | v2 `services/{id}/recovery`, service preview and execute | TUI [#191](https://github.com/service-lasso/service-lasso-tui/issues/191) |
| Terminal attach, stdin | Done (xterm) | Develop: `t` attaches read-only. `F2` and Enter confirm input and resize. `Ctrl+]` detaches. | Missing | v2 `services/{id}/terminal` | TUI [#189](https://github.com/service-lasso/service-lasso-tui/issues/189), Core [#1869](https://github.com/service-lasso/service-lasso/issues/1869) |

### Authoring, registry, brokers

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Scaffold a service (`service init`) | n/a | n/a | Done with `--template-root`; default gate blocked on a published template tag | none | CLI #8 |
| Register a released service | Partial (catalog, archives) | Develop: the Register view shows Core availability and the public allowlist; enter tag, expected commit and manifest SHA-256, preview the resolved target service, type the exact phrase, execute once and track the durable operation, then refresh Installed and Services. A malformed selection is refused locally; a Core without the routes reports registration unsupported. | Done (`service register`, `service operation`) | v2 `register/availability`, `register/preview`, `register/execute`, `operations/{id}` | TUI unit tests cover closed decoders, validation, decline, wrong phrase, single execute and operation readback. Real-Core E2E refuses malformed and unapproved selections with zero execute, then registers for real against Core's owned loopback release fixture: preview, decline (no execute), preview, exact phrase, one execute, `service_registration succeeded/completed` readback and the service visible from Core. No network or credentials are needed. TUI [#227](https://github.com/service-lasso/service-lasso-tui/issues/227), [#239](https://github.com/service-lasso/service-lasso-tui/issues/239); Core #2122, #2138 |
| Catalog install | Done | Develop: guarded install through the v2 catalog availability, preview, typed confirmation, execute and operation readback; the shipped E2E installs from the owned offline fixture catalog | Missing | v2 `catalog/{id}/install/*`, `operations/{id}` | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192), Core #2098 |
| Secrets Broker screens | Done | Develop: read-only inventory references and consuming services; no reveal path | Missing | v2 `secrets-broker` | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192), Core #2098 |

### Operator experience and distribution

| Capability | Service Admin | TUI | CLI | Evidence / issue |
|---|---|---|---|---|
| Help overlay | Done (Help Center) | Done: contextual `?` help; Esc closes | n/a (generated `--help`) | Reducer and ordinary terminal E2E; TUI [#184](https://github.com/service-lasso/service-lasso-tui/issues/184) |
| Command palette | Done (cmdk) | Done: `Ctrl+K` and `:` open navigation to views and services | n/a (shell completion Done) | TUI [#185](https://github.com/service-lasso/service-lasso-tui/issues/185) |
| Themes, high contrast | Done | Done: `default`, `light` and `high-contrast` via `--theme` or a profile/file key; `NO_COLOR` forces monochrome | n/a | `operator_theme.go`, SPEC-188; TUI [#188](https://github.com/service-lasso/service-lasso-tui/issues/188) |
| Scriptable output (`--json`, exit codes) | n/a | n/a | Done | CLI README |
| `service.json` provider manifest, stamped at release | Done | Done | Done | TUI `scripts/stamp-service-json.mjs`; CLI `scripts/` |
| Platforms | web | win32-x64, linux-x64/arm64, darwin-x64/arm64 (macOS 12+ only, Go 1.26) | same five, native SEA; no Windows arm64 | `service.json`, release notes |
| Real-Core E2E | Cypress, Playwright | Development runs ordinary v2 navigation, forms, cancellation, live projections, fleet and managed terminals on Linux, macOS and Windows ConPTY | Linux real-Core suite, plus GA smoke | `.github/workflows/local-e2e.yml`; TUI [#186](https://github.com/service-lasso/service-lasso-tui/issues/186), [#187](https://github.com/service-lasso/service-lasso-tui/issues/187) |

## What the TUI can do that the CLI cannot

Interactive Stack Monitor; logs view with search and streaming; typed Config,
Setup, Declared Actions, Updates and Removal forms; pinned-release check and
install; managed terminal attachment; favorites; reconnect-safe confirmation flow with retained operation
records; masked login. Shared metadata-only profiles and credential environment
selection are available in both published clients.

## What the CLI can do that the TUI cannot

Scaffold (`service init`) services; scripted,
non-interactive JSON output; named connection management; shell completion;
reading `instance inspect` identity and capability detail.

The #191 develop coverage is recorded separately from the published GA receipts
above. Fleet restart is a confirmed stop-all followed by a newly previewed and
separately confirmed start-all.

The #192 develop coverage adds read-only Secrets Broker, catalog install and the
local instance picker. The #227 develop coverage adds released-service
registration through the same guarded preview, typed confirmation, one execute
and durable readback, refreshing Installed and Services. Catalog install requires a fresh bound preview and the
exact typed confirmation phrase; declining sends no execute. The instance picker
switches the session only to an already-configured profile with the same
normalised loopback origin, using that profile's own credential, and never
persists a token or instance origin. The shipped E2E installs from the owned
offline fixture catalog served by Core's operator-e2e fixture (TUI #236); it is
not exercised against a remote catalog.

## Prioritised gaps

1. **CLI follow-up** covers variables, endpoints, health history and service history reads, plus guided typed-form and removal execution.
2. **Later parity** covers any remaining CLI-only catalog/instance operations; the TUI-side #192 gaps are delivered on develop.

## Out of scope for the TUI

Admin template screens (`chats`, `users`, `tasks`, `apps`), a TypeScript/Ink
rewrite (rejected in `framework-decision.md`), direct `POST /api/services/{id}/{action}`
lifecycle calls, and any secret reveal.

## Phase 3b service scope (#273)

L2 `p` Access shows the admitted current actor kind and **runtime** effective permission names. Service-specific grants are **not reported by Core**; group templates/catalogue never establish grants. L2 `k` Secrets filters exact consuming service membership from the closed reference inventory, with reference/provider/namespace/reference-state only. Mapping, provider lifecycle/health and WebDAV grants are not reported. Partial/truncated inventory cannot establish an empty service inventory. Reveal and KV write remain web-only by policy.

Variables show the admitted name, logical scope and set/unset/masked observation. RESOLVED/TEMPLATE, visibility, source and values are not reported; `y` refuses copy for every current DTO row, including masked rows. Admin Variables placement belongs to #277; no global inventory is inferred from a service read. Overview reports unavailable PID/start/run/isolation/build/install paths (Core #2156). Declared/installed versions remain on the existing Installed projection as package metadata; the service Overview does not infer a live process version.

Proof: scoped service parity tests, existing closed Security/Broker/Variables decoder tests, actor/service custody, paging/expiry tests, two-size shared renderer goldens; native and hosted evidence recorded in the issue PR.

Upstream projection owners: Core #2160 service grants; #2161 public variable metadata/global inventory; #2162 mapping/provider/WebDAV metadata. Core #2156 retains process/header facts and #2157 fleet status.

Real Broker limitation: normal browser-generated secret inventory is unavailable through exact Core929f6f89 due to source-ID admission defect [Core #2163](https://github.com/service-lasso/service-lasso/issues/2163). Native unavailable rendering is verified separately from closed positive fixture membership rendering.

| Presentation settings | Done | L1 `,` and Help: theme, ASCII, cadence, future mouse preference | n/a | Metadata-only `tui-preferences.json` | SPEC-276 PREF-1; no runtime mutation. |
| Help routines and search | Done | Generated current-level keymap plus `/` topic search | n/a | Scoped binding registry | SPEC-276 HELP-1; focused search keeps printable keys literal. |

## Phase 3a Stack signals (#274)

SPEC-274 adds eight scoped tiles, UPD from the admitted service updateStatus,
REC `N/R`, a generation-bound Favorites strip and an independent live visible
Inbox chip. Network first-page allocations and Traefik entrypoint intent are
reported as such; neither establishes listening sockets or proxy health.
Broker inventory read availability does not establish provider health/lockouts.
Core uptime is reported; lane/log volume remain unavailable. Ports, Broker
locks, recovery state and public endpoint URL limits are explicit in Stack.
Current operator/v2 endpoint DTOs contain no admitted public URL, so `y` copy
is withheld rather than manufacturing an address. Core follow-up:
[service-lasso#2157](https://github.com/service-lasso/service-lasso/issues/2157).
These are contract gaps, not completed web parity or policy-only exclusions.

## Phase 3c Admin and Activity (#277)

| Surface | TUI admission and evidence | Remaining Core contract |
| --- | --- | --- |
| Runtime | Read-only Core observation/uptime table and L2 detail from stack-runtime | Status/summary and last check/restart times: Core #2164 |
| Network / Routes | One scoped endpoint record per table row; stable-ID L2 detail | Bind/public URL and route host/path/target URL: Core #2164; no inferred copy |
| Installed | Scoped declared version/tag and installed/configured/running metadata | Package and filesystem paths: Core #2164 |
| Variables | Admin placement explicitly reports global inventory unavailable; service Variables stays under its service | Global and public metadata: Core #2161 |
| MCP / Security | Closed read-only metadata tables; L2 separates template grants from actor grants | Connection/clients/role matrix/approvals and assignments/mappings: Core #2164 |
| Telemetry | Admitted aggregate signal records and L2 detail | No reported time series; TUI #281 owns subsequent chart scope |
| Activity | Filter-bound Inbox counters, admitted Queue plan badge, row-level Audit integrity/source limits | Hidden totals require their own read; durable event counts and whole-chain/source coverage: Core #2164 |

These are admitted terminal views, not claims that absent Web fields are implemented.
No secret values, clipboard URL/path inference, v1 fallback or new mutation authority.
SPEC-277 and `operator_admin_records_test.go` bind table/detail/loading/empty/error
renderer evidence to 80×24 and 120×36. Native/hosted exact-candidate proof is
recorded in the issue-linked delivery report.
