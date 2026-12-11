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
| Catalog install | Catalog `Enter` reads availability and preview; type the exact displayed phrase | `/catalog`, `/catalog/{packageID}/install/availability`, `/catalog/{packageID}/install/preview`, `/catalog/{packageID}/install/execute` | `catalog` (read/unavailable); install unit only |
| Register released service | Register view (palette); pick an allowlisted repo, enter tag, 40-hex commit and 64-hex manifest SHA-256; `Enter` previews; type the exact displayed phrase | `/register/availability`, `/register/preview`, `/register/execute` | `register` (v2 driver) |
| Logs view/search | Logs (`l`); `/` search; `f` stream filter; `n` next page | `/services/{id}/logs` (`stream`, `search`) | unit only |
| Inbox and queue | Inbox `Enter`/`e` mark read, `Alt+V` visibility; Queue `Enter`/`e` plan execute, `Alt+A` acknowledge, `Alt+Q` defer | `/inbox`, `/queue`, `/inbox/{rowID}`, `/queue/{rowID}/preview`, `/queue/{rowID}/acknowledge`, `/queue/{rowID}/defer` | `inbox`, `queue` (read); actions unit only — **Core gap:** current Core develop does not serve this v2 mutation (no runnable path), so the TUI shows it unavailable |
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
- **Queue acknowledge and defer.** Queue `Enter` on an open or deferred row drafts `queue_acknowledge`; `Alt+Q` switches to `queue_defer` with a typed future UTC time. `Enter` reviews and a second `Enter` sends one `POST /queue/{rowId}/acknowledge|defer`.

Inbox and queue writes are reversible review preferences, so like `service_meta_patch` they use compare-and-swap instead of a typed phrase. The TUI requests discovery with `mutations=cas`; Core then advertises these four capabilities with the `projection_revision` binding (operator profile, read and config-write scopes, no confirmation), and the TUI admits only that exact shape. `expectedRevision` is the `sourceRevision` of the page the draft was built from. The TUI re-reads that same page (service and filter) before dispatch, and Core recomputes it and refuses any change with `revision_conflict`.

## Core gaps found by the E2E tripwires

- Queue plan execute: queue rows carry `planId: null`, so no queue plan can execute.
- Catalog install: the operator-e2e fixture exposes no local catalog archive source.
