# Parity matrix: TUI, CLI, Service Admin and Core

Last reviewed 2026-12-05 (Australia/Melbourne) against TUI `2026.12.4-e107d21`
(GA), CLI `2026.12.4-5ecd827` (GA), Core `2026.12.4-3362a42` (GA) and
`lasso-serviceadmin` `1.0.0-rc.1` (`develop` dd4aa4b). Parent tracker: #159.
Projection rows below include the 2026-12-06 development verification.

This is the single place to see what each client can do against Core. It
supersedes the "nothing is implemented" banner in
[`serviceadmin-parity-design.md`](serviceadmin-parity-design.md), which stays
the design reference (screen map, mockups, keymap).

**Legend:** Done = shipped and exercised against a real Core or covered by tests ·
Partial = shipped with limitations · Missing = not built · n/a = not meant for
that client. Development results name their Core revision.

## Live operator reads on develop

Core `b637eee9491b97f968c0c1d76e572b8a783632ba` supplies records for Graph,
Variables, Endpoints, Health History, History, Inbox, Queue and Audit. The
ordinary terminal suite opens each view, reads through the real Core router,
and observes a rendered row. It also makes one confirmed favorite change and
verifies it by reading the API and refreshing the screen. [Core #2065](https://github.com/service-lasso/service-lasso/issues/2065) and [TUI #159](https://github.com/service-lasso/service-lasso-tui/issues/159).

## Matrix

### Connection and identity

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Choose a runtime (URL, profile) | Done (proxy to one Core) | Done: `--api`, `--profile`, `--connections`, `--connect`, `p` selector | Done: `--core-url`, named `connection`, `config` | `/api/health`, `/api/operator/v2/discovery` | TUI `docs/capability-matrix.md` TUI-CONNECTION-001..006; CLI README. Not shared between clients: CLI [#95](https://github.com/service-lasso/service-lasso-cli/issues/95) |
| Authenticate (local token, OAuth bearer) | Done (sign-in, first-run) | Done: local-admin token env, masked login, `oauth-bearer` profiles | Done: `SERVICE_LASSO_CORE_TOKEN` env, never saved | `x-service-lasso-admin-token`, Bearer | `internal/api/admission.go`, `internal/api/connections.go`; CLI `src/core-client.ts` |
| First-run setup / break-glass | Done | Missing | n/a | `/api/runtime/auth/first-run*` | Low priority; Admin owns onboarding |
| Show client version | Done | Implemented on develop (`--version`; release stamping pending next release) | Partial (native correct; portable prints `0.1.0`) | n/a | TUI [#183](https://github.com/service-lasso/service-lasso-tui/issues/183); CLI [#94](https://github.com/service-lasso/service-lasso-cli/issues/94) |
| Local multi-instance picker | Partial | Partial (profiles only) | Partial (named connections) | `~/.service-lasso/instances.json` (no route) | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |

### Reads

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Fleet dashboard / Stack Monitor | Done | Done: themed Stack, check charts, uptime, restarts, incidents | Missing | v2 `stack-runtime`, `health-check-samples` | `internal/app/operator_home.go`, `operator_checks.go`; PRs #113-#144; Core #1973 |
| Service list, filter, paging, favorites filter | Done | Done (`f`, `n`, `F`) | Done: `operator services`, `service list` | v2 `services` | `operator_filters.go`, `operator_pages.go`; CLI `src/index.ts` |
| Service detail | Done | Done | Done: `operator detail` | v2 `services/{id}` | `operator_service_details_view.go`, SPEC-152 |
| Dependency graph | Done | Development E2E shows a declared edge | Missing | v2 `graph` | Core #2065, TUI #159 |
| Variables, endpoints / network / routes | Done | Development E2E shows resolution and endpoint rows | Missing | v2 `variables`, `endpoints`; v1 `/api/variables`, `/api/network` | Core #2065, TUI #159 |
| Health and health history | Done | Check samples and development E2E transition history | Missing | v2 `health-check-samples`, `health-history` | Core #2065, TUI #159 |
| History, inbox, queue, audit | Done | Development E2E renders rows from each route | Missing | v2 `history`, `inbox`, `queue`, `audit` | Core #2065, TUI #159 |
| Logs: read, search, stream | Done | Done (`l`, `/`, `f`, `n`) | Missing | v2 `logs` (real, `service:diagnose`) | `operator_logs_view.go`, `operator_log_search.go`, `docs/operator-log-search.md`; CLI [#93](https://github.com/service-lasso/service-lasso-cli/issues/93) |
| Telemetry, metrics | Done | Partial (Stack tiles only) | Missing | v1 `/api/telemetry`, `/api/metrics` | TUI [#190](https://github.com/service-lasso/service-lasso-tui/issues/190); Core #1973 |
| Security, MCP, Installed, Routes screens | Done | Missing (unsupported sidebar placeholders removed on develop) | Missing | v1 `/api/security`, `/api/mcp` | TUI [#184](https://github.com/service-lasso/service-lasso-tui/issues/184), [#190](https://github.com/service-lasso/service-lasso-tui/issues/190) |
| Favorites / layout metadata | Done | Development E2E confirms favorite and reads it back | Missing | v2 `meta`, scoped CAS through discovery | `docs/operator-metadata.md`; Core #2065, TUI #159 |

### Lifecycle and guarded writes

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Install, config, start, stop, restart | Done (direct routes) | Done: availability, preview, `y` confirm, execute, readback | Done, manual: `operator availability|preview|execute|operation` | v2 lifecycle (durable) | TUI `scripts/local-e2e-lifecycle.mjs` (Linux, Windows ConPTY, macOS); CLI `tests/real-core-durable-acceptance.test.js`. Ergonomics: CLI [#92](https://github.com/service-lasso/service-lasso-cli/issues/92) |
| Operation readback after reconnect, no replay | n/a | Done | Done (`operator operation`) | v2 `operations/{id}` | TUI `operator_restore.go`; CLI README |
| Bounded wait on an operation | n/a | Done (polls readback) | Missing | v2 readback | CLI [#92](https://github.com/service-lasso/service-lasso-cli/issues/92) |
| Cancel | n/a | Done (`c`, only when advertised); E2E missing | Done (`operator cancel`, `too_late` verified) | v2 `operations/{id}/cancel` | TUI [#186](https://github.com/service-lasso/service-lasso-tui/issues/186) |
| Reload | Done | Partial: shown unavailable | n/a | `unsupported_capability` in v2 availability | Core limitation; revisit when Core supports it |
| Start all / stop all | Done | Missing | Missing | v1 `/api/runtime/actions/startAll|stopAll`, no v2 | TUI [#191](https://github.com/service-lasso/service-lasso-tui/issues/191) |
| Config edit | Done (Monaco, backups, drift) | Done: typed fields; Partial: no backups, drift, `$EDITOR` | Partial (`service_configure` via preview/execute) | v2 `config-form` | `operator_config_batch.go`, issue #157/#158 |
| Setup steps | Done | Done (typed form, E2E marker file) | Missing | v2 `setup-form` | `scripts/local-e2e-forms.mjs` |
| Declared actions | Done | Done (read-only inspection plus typed payload form) | Missing | v2 `action-form` | `docs/declared-action-inspection.md` |
| Updates: check, download, install | Done | Done (forms, pinned-release check and install) | Partial (`update_check`, `update_download`) | v2 `update-form`, pinned-release | `operator_pinned_release.go`, PRs #150, #154 |
| Removal | Done | Done (form; explicit unavailable when disabled) | Missing | v2 `removal-form`; Core #1543 | `local-e2e-forms.mjs` |
| Recovery, doctor, restart preflight | Done | Missing | Missing | v1 `/api/recovery`, `/api/services/{id}/recovery*` | TUI [#191](https://github.com/service-lasso/service-lasso-tui/issues/191) |
| Terminal attach, stdin | Done (xterm) | Missing | Missing | v1 terminal routes; Core #1869 | TUI [#189](https://github.com/service-lasso/service-lasso-tui/issues/189) |

### Authoring, registry, brokers

| Capability | Service Admin | TUI | CLI | Core API | Evidence / issue |
|---|---|---|---|---|---|
| Scaffold a service (`service init`) | n/a | n/a | Done with `--template-root`; default gate blocked on a published template tag | none | CLI #8 |
| Register a released service | Partial (catalog, archives) | Missing | Done (`service register`, `service operation`) | `POST /api/runtime/actions/importService` | CLI README, `src/core-client.ts` |
| Catalog install | Done | Missing | Missing | v1 `/api/catalog*` | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |
| Secrets Broker screens | Done | Missing (read-only, no reveal decided) | Missing | broker proxy routes | TUI [#192](https://github.com/service-lasso/service-lasso-tui/issues/192) |

### Operator experience and distribution

| Capability | Service Admin | TUI | CLI | Evidence / issue |
|---|---|---|---|---|
| Help overlay | Done (Help Center) | Implemented on develop: contextual `?` help; Esc closes | n/a (generated `--help`) | Reducer and ordinary terminal E2E; TUI [#184](https://github.com/service-lasso/service-lasso-tui/issues/184) |
| Command palette | Done (cmdk) | Missing | n/a (shell completion Done) | TUI [#185](https://github.com/service-lasso/service-lasso-tui/issues/185) |
| Themes, high contrast | Done | Partial: one palette, `NO_COLOR` | n/a | `operator_theme.go`; TUI [#188](https://github.com/service-lasso/service-lasso-tui/issues/188) |
| Scriptable output (`--json`, exit codes) | n/a | n/a | Done | CLI README |
| `service.json` provider manifest, stamped at release | Done | Done | Done | TUI `scripts/stamp-service-json.mjs`; CLI `scripts/` |
| Platforms | web | win32-x64, linux-x64/arm64, darwin-x64/arm64 (macOS 12+ only, Go 1.26) | same five, native SEA; no Windows arm64 | `service.json`, release notes |
| Real-Core E2E | Cypress, Playwright | Linux, Windows ConPTY (flaky once), macOS exploratory; start/stop only | Linux real-Core suite, plus GA smoke | `.github/workflows/local-e2e.yml`; TUI [#186](https://github.com/service-lasso/service-lasso-tui/issues/186), [#187](https://github.com/service-lasso/service-lasso-tui/issues/187) |

## What the TUI can do that the CLI cannot

Interactive Stack Monitor; logs view with search and streaming; typed Config,
Setup, Declared Actions, Updates and Removal forms; pinned-release check and
install; favorites; reconnect-safe confirmation flow with retained operation
records; OAuth-bearer profiles and masked login.

## What the CLI can do that the TUI cannot

Scaffold (`service init`) and register (`service register`) services; scripted,
non-interactive JSON output; named connection management; shell completion;
reading `instance inspect` identity and capability detail.

## Prioritised gaps

1. **TUI basics**: release `--version` [#183](https://github.com/service-lasso/service-lasso-tui/issues/183);
   `?` help overlay and sidebar clean-up [#184](https://github.com/service-lasso/service-lasso-tui/issues/184).
2. **TUI navigation**: command palette [#185](https://github.com/service-lasso/service-lasso-tui/issues/185).
3. **Test coverage**: lifecycle cancel E2E [#186](https://github.com/service-lasso/service-lasso-tui/issues/186);
   stabilise Windows ConPTY [#187](https://github.com/service-lasso/service-lasso-tui/issues/187).
4. **CLI parity with Core v2**: one-step lifecycle and `--wait` [#92](https://github.com/service-lasso/service-lasso-cli/issues/92);
   read commands (logs, forms, graph, stack-runtime) [#93](https://github.com/service-lasso/service-lasso-cli/issues/93);
   portable `--version` [#94](https://github.com/service-lasso/service-lasso-cli/issues/94);
   shared profiles [#95](https://github.com/service-lasso/service-lasso-cli/issues/95).
5. **TUI appearance**: themes and high contrast [#188](https://github.com/service-lasso/service-lasso-tui/issues/188).
6. **Admin parity screens**: Security, MCP, Telemetry, Network, Installed [#190](https://github.com/service-lasso/service-lasso-tui/issues/190);
   fleet actions and recovery [#191](https://github.com/service-lasso/service-lasso-tui/issues/191);
   terminal attach [#189](https://github.com/service-lasso/service-lasso-tui/issues/189).
7. **Later parity**: Secrets Broker read-only, catalog install, instance picker [#192](https://github.com/service-lasso/service-lasso-tui/issues/192).

## Out of scope for the TUI

Admin template screens (`chats`, `users`, `tasks`, `apps`), a TypeScript/Ink
rewrite (rejected in `framework-decision.md`), direct `POST /api/services/{id}/{action}`
lifecycle calls, and any secret reveal.
