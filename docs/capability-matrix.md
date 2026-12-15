# TUI capability matrix

This matrix describes the current `develop` code on this branch. It is derived
from `internal/app/operator_reducer.go`, the per-view `internal/app/operator_*.go`
files, `cmd/service-lasso-tui/startup.go`, `internal/api/connections.go` and the
E2E drivers under `scripts/`. The previous matrix is preserved at
[the historical capability matrix](history/capability-matrix-history.md).

Route paths in the third column are relative to `/api/operator/v2` unless marked
`v1`. The TUI uses Core's operator/v2 contract for operator data; the only
non-v2 operator routes are pinned-release check/install.

| Capability | TUI (key/view or not in TUI) | Core route family used | E2E coverage |
|---|---|---|---|
| Stack overview, service details, discovery and metadata | Stack `overview` and Services `detail`; `1`/`2`/`3` detail tabs; Metadata view `Enter`/`e` for favorite/layout | `/discovery`, `/services`, `/services/{id}`, `/services/{id}/meta` (GET/PATCH) | `v2` (overview/global reads), `metadata` |
| Fleet start/stop, runtime reload and autostart | Stack/Fleet `A` start all, `Z` stop all; Reload runtime and Automatic startup on/off rows (extended projection); or Fleet row `Enter`/`e`; typed confirmation | `/runtime/availability`, `/runtime/preview`, `/runtime/execute` | `fleet-start`, `fleet-stop` |
| Service start/stop/restart/reload | Lifecycle `Enter`/`e`; `L` preselects Reload; typed confirmation | `/services/{id}/lifecycle-availability`, `/services/{id}/preview`, `/services/{id}/execute` | `lifecycle` (start/reload/stop); restart unit only |
| Service remove (retain data) | `d` Removal; typed confirmation; requires stopped, unprotected service without dependents | `/services/{id}/removal-form`, `/services/{id}/preview`, `/services/{id}/execute` | `removal` (decline, confirm, Windows `platform_unsupported`) |
| Config edit/apply | Config `Enter`/`e`; typed field/catalog editing; `Enter` previews, typed confirmation applies | `/services/{id}/config-form`, `/services/{id}/config-preview`, `/services/{id}/execute` | `config` (read); apply unit only — **Core gap:** current Core develop does not serve this v2 mutation (no runnable path), so the TUI shows it unavailable |
| Config backups, diff and restore | Config `h` History sub-tab; `Enter` bounded redacted diff; `r` guarded restore with typed phrase and one durable execute | `/services/{id}/config/backups`, `.../backups/{revision}/diff`, `.../config/drift`, `.../backups/{revision}/restore/{preview,execute}` | `config-history` (forms driver, `config-history`) |
| Setup steps | Setup `Enter`/`e`; `Ctrl+F` force, `Alt+M` include manual; typed confirmation | `/services/{id}/setup-form`, `/services/{id}/preview`, `/services/{id}/execute` | `setup` |
| Declared actions | Actions `Enter`/`e`; `Alt+PgUp`/`Alt+PgDn` inspect declaration; typed confirmation | `/services/{id}/action-form`, `/services/{id}/preview`, `/services/{id}/execute` | `declared_actions` (read); execution unit only — **Core gap:** current Core develop does not serve this v2 mutation (no runnable path), so the TUI shows it unavailable |
| Updates check/download/install | Updates rows `Enter`/`e`; typed confirmation | `/services/{id}/update-form`, `/services/{id}/preview`, `/services/{id}/execute` | `updates` (read), `cancel` (update_download); check/install unit only |
| Pinned release | Lifecycle `Check new releases` row for `@tui`/`@cli`; type `install <service> <candidateTag>` | v1 `/api/services/{id}/pinned-release/check`, v1 `/api/services/{id}/pinned-release/install` | `run-pinned-release-e2e.mjs` / `pinned-release-pty.py` |
| Catalog install | Catalog `Enter` reads availability and preview; type the exact displayed phrase | `/catalog`, `/catalog/{packageID}/install/availability`, `/catalog/{packageID}/install/preview`, `/catalog/{packageID}/install/execute` | `catalog-install` (shipped driver: declined preview, typed phrase, one execute, installed readback against the owned fixture archive) |
| Register released service | Register view (palette); pick an allowlisted repo, enter tag, 40-hex commit and 64-hex manifest SHA-256; `Enter` previews; type the exact displayed phrase | `/register/availability`, `/register/preview`, `/register/execute` | `register` (v2 driver; positive path via Core's loopback release fixture) |
| Lifecycle permission denial | `oauth-bearer` profile with a read-only token; the lifecycle view shows Core's `permission denied` per action and refuses a draft | `/services/{id}/lifecycle-availability` (Core answers 403 `permission_denied` to `/services/{id}/preview` and audits `mcp.action.denied`) | `permission-denial` (forms driver, guarded OAuth fixture) |
| Logs view/search | Logs (`l`); `/` search; `f` stream filter; `n` next page | `/services/{id}/logs` (`stream`, `search`) | unit only |
| Inbox and queue | Inbox `Enter`/`e` mark read, `Alt+V` visibility; Queue `Enter`/`e` plan execute, `Alt+A` acknowledge, `Alt+Q` defer | `/inbox`, `/queue`, `/inbox/{rowID}`, `/queue/{rowID}/preview`, `/queue/{rowID}/acknowledge`, `/queue/{rowID}/defer` | `inbox-mark-read`, `inbox-visibility`, `queue-defer`, `queue-acknowledge`, `queue-execute` (shipped driver) |
| Graph, variables, endpoints, health, audit, history | Graph, Variables, Endpoints, Health, Audit and History views; `f` filters where available, `n` next page | `/graph`, `/services/{id}/variables`, `/services/{id}/endpoints`, `/services/{id}/health-history`, `/audit`, `/services/{id}/history` | `graph`, `variables`, `endpoints`, `health`, `audit`, `history` |
| Secrets Broker rows | Secrets Broker view; read-only references, providers, namespaces, status and consuming services | `/secrets-broker` | `secrets-broker` |
| Instances | Instances `Enter` switches only to a selected loopback instance with exactly one matching configured profile (or the current profile) | `/instances` | `instances` (read); switch unit only |
| Admin security, MCP, network, installed, routes and telemetry | Security, MCP, Network, Installed, Routes and Telemetry views; read-only; `r`, `n` | `/security`, `/mcp`, `/network`, `/installed`, `/routes`, `/telemetry` | `security`, `mcp`, `network`, `installed`, `routes`, `telemetry` |
| Terminal sessions | Services `t` attach read-only; `F2` then `Enter` enables input and resize; `F2` returns to read-only; `Ctrl+]` detaches | `/services/{id}/terminal`, `/attach`, `/output`, `/input/preview`, `/input/enable`, `/input`, `/resize`, `/detach` | `terminal` |
| Themes | `--theme default\|light\|high-contrast`; profile/top-level theme keys; `NO_COLOR` overrides | Client-side only | unit only |
| Doctor and recovery history | Recovery `Enter`/`e` runs the doctor; `n` pages redacted history | `/services/{id}/recovery`, `/services/{id}/preview`, `/services/{id}/execute` | `doctor` |

## Not in the TUI (by design or pending)


- **Import service.** There is no service import flow.
- **Backups and restore.** No generic backup/restore view or action exists.
- **Secrets writes.** The Secrets Broker is read-only; it never writes a secret
  or requests/renders a secret value.

## Core #2128 operator writes

Core #2128 serves the writes the shipped-path E2E (#226) used to record as BLOCKED. TUI #233 wires them and the shipped-path E2E now drives each one through the terminal against real Core and checks a fresh Core readback:

- **Config apply.** Config `Enter` on an editable scalar field drafts `config_patch`. `Enter` previews through `POST /services/{id}/config-preview`, and the typed `confirm config-patch <hex>` phrase executes once. Core re-derives the draft, refuses drift, saves with a backup and audits the save. Fields stay read-only for actors without config write.
- **Declared action run.** Declared Actions `Enter` drafts `declared_action_run`, previews through the generic preview route and executes only after the typed `confirm declared-action-run <hex>` phrase. Actions that need a payload or a different service state stay unavailable with Core's reason.
- **Inbox mark-read and visibility.** Inbox `Enter` drafts `inbox_mark_read`; `Alt+V` switches to `inbox_set_visibility`. `Enter` reviews and a second `Enter` sends one `PATCH /inbox/{rowId}`.
- **Queue acknowledge and defer.** Queue `Enter` on a row without an admitted plan drafts `queue_acknowledge`; on a planned row `Alt+A` switches to it. `Alt+Q` switches to `queue_defer` with a typed future UTC time. `Enter` reviews and a second `Enter` sends one `POST /queue/{rowId}/acknowledge|defer`.

Inbox and queue writes are reversible review preferences, so like `service_meta_patch` they use compare-and-swap instead of a typed phrase. The TUI requests discovery with `mutations=cas`; Core then advertises these four capabilities with the `projection_revision` binding (operator profile, read and config-write scopes, no confirmation), and the TUI admits only that exact shape. `expectedRevision` is the `sourceRevision` of the page the draft was built from. The TUI re-reads that same page (service and filter) before dispatch, and Core recomputes it and refuses any change with `revision_conflict`.

## Queue plan execute (Core #2133, TUI #236)

Core attaches a `planId` to open service queue rows whose kind has a closed remediation: `update` → `update_check`, `config_drift` → `service_configure`, `blocked_start` → `service_start`, `failed_check` and `recovery` → `service_restart`. Other rows keep `planId: null` and stay acknowledge/defer only.

- **Discovery.** The TUI requests `/discovery?metadata=cas&mutations=cas&plans=queue`. Core then advertises `queue_plan_execute` with the operator profile, read and lifecycle-write scopes, `confirmationPolicy: required` and the `projection_revision` binding; the TUI admits only that exact shape. Older TUIs never send `plans=queue`, so their discovery is unchanged.
- **Draft.** Queue `Enter` on an open planned row drafts `queue_plan_execute` only when discovery admits it; otherwise it drafts `queue_acknowledge`.
- **Preview.** `Enter` sends `POST /queue/{rowId}/preview` with the `sourceRevision` of the page the draft was built from. Core recomputes that page, refuses a change with `revision_conflict`, re-preflights the remediation and returns the targets, the remediation effects plus `acknowledge_queue`, and a `confirm queue-plan-execute <hex>` phrase. Esc declines and sends nothing.
- **Execute.** Typing the exact phrase sends one `POST /services/{id}/execute`. Before dispatch the TUI re-reads the same queue page (service and filter). Core re-checks the row, the page revision and the remediation plan, requires both the queue-plan and the remediation's own permission, runs the remediation as one durable operation, acknowledges the row only on success and audits `operator.action.plan_execute`. Replaying the idempotency key returns the same operation.

## Catalog install E2E

The Core operator-e2e fixture serves an owned offline catalog: a loopback GitHub-style release API with one `catalog-e2e.zip` archive for package `catalog-e2e-package` (service `catalog-e2e`). The shipped driver declines one preview, then types the phrase, executes once and reads back the package as installed.

## Phase 3b service scope (#273)

L2 `p` Access shows the admitted current actor kind and **runtime** effective permission names. Service-specific grants are **not reported by Core**; group templates/catalogue never establish grants. L2 `k` Secrets filters exact consuming service membership from the closed reference inventory, with reference/provider/namespace/reference-state only. Mapping, provider lifecycle/health and WebDAV grants are not reported. Partial/truncated inventory cannot establish an empty service inventory. Reveal and KV write remain web-only by policy.

Variables show the admitted name, logical scope and set/unset/masked observation. RESOLVED/TEMPLATE, visibility, source and values are not reported; `y` refuses copy for every current DTO row, including masked rows. Admin Variables placement belongs to #277; no global inventory is inferred from a service read. Overview reports unavailable PID/start/run/isolation/build/install paths (Core #2156). Declared/installed versions remain on the existing Installed projection as package metadata; the service Overview does not infer a live process version.

Proof: scoped service parity tests, existing closed Security/Broker/Variables decoder tests, actor/service custody, paging/expiry tests, two-size shared renderer goldens; native and hosted evidence recorded in the issue PR.

Upstream projection owners: Core #2160 service grants; #2161 public variable metadata/global inventory; #2162 mapping/provider/WebDAV metadata. Core #2156 retains process/header facts and #2157 fleet status.

Real Broker limitation: normal browser-generated secret inventory is unavailable through exact Core929f6f89 due to source-ID admission defect [Core #2163](https://github.com/service-lasso/service-lasso/issues/2163). Native unavailable rendering is verified separately from closed positive fixture membership rendering.

## Browser onboarding and presentation (#276)

Startup reads only public GET `/api/runtime/security` policy.firstRunPending and
GET `/api/setup/status` setupMode. The closed public decoder returns only two
first-run booleans. A public configured local operator/token identity with
credentialsAcknowledged=true and no firstRunPending is established; Broker
setupMode alone then describes operational vault availability and does not reopen
first-run. This decision never uses presence of a TUI token. A fresh blank vault
without acknowledged configured identity still gates startup; pending credential
acknowledgement always dominates. Setup, credential reveal and acknowledgement remain browser-only.
No browser launches or TUI setup mutations exist. `--service-admin-origin` wins
above profile `serviceAdminOrigin`; both require a validated origin without
userinfo, path, query or fragment (HTTPS except loopback HTTP). Core does not
report an authoritative Service Admin address, so absence is displayed explicitly.
Initial unsupported policy discovery preserves ordinary authenticated startup;
a successfully observed pending gate cannot be cleared by a failed read.

L1 comma and L1 Help open settings; Escape restores the underlying row. Theme,
ASCII, cadence and inactive future mouse preference live in the existing
metadata-only preferences file, preserving keysRevision and foreign keys. Explicit
CLI/profile/file theme selection takes precedence at startup, as does explicit
CLI ASCII. Save failures retain session choices and display a safe error. Help
is generated from scoped bindings and includes searchable task routines.

Core #2158 tracks the missing authoritative Service Admin origin projection.
Core #2159 records the investigated ordinary-fixture readiness distinction;
configured acknowledged identity is established even when Broker setupMode remains.

Stack fleet signals (#274, SPEC-274): eight tiles, current actor-bound visible
Inbox refresh (exact count only for complete untruncated pages; `+` marks partial),
scoped favorites and update metadata. Network allocation/Traefik intent remain
separate from actual socket/proxy health. REC, Broker health/lockouts, Core lane/
log volume and public endpoint URLs are not reported by Core; no endpoint copy
binding is admitted. Core #2157 owns the missing closed projections. Local
source/golden, isolated-runtime, native capture and hosted evidence are distinct.

### Admin/Activity Phase 3c (#277)

Admin metadata tables use existing actor-bound closed v2 reads; Enter opens one
DTO by stable row identity at L2 and Escape restores its L1 row. Runtime adds a
Core-only stack-runtime read. Admin Variables is a navigation placement reporting
Core #2161's missing global inventory, never an aggregation of service variables.
Network/Routes/Installed copy remains unavailable without admitted public fields.
MCP and Security are read-only. Missing Web metadata is explicit under Core #2164.
Inbox counts cover only the current admitted filter and label partial/retained
windows; hidden and visible global totals are not inferred. Queue badges show
only planId and do not authorize execution. Audit integrity is per projected row,
with mixed/unverified states and unknown durable count/whole-chain coverage.
