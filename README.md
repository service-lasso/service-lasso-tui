# Service Lasso TUI

Keyboard-first terminal operator interface for the Service Lasso runtime HTTP
APIs.

## Rust operator

Run `cargo run --locked --release --manifest-path rust/Cargo.toml` from this
repository to connect to a local Core. Add `-- --connect` for interactive
setup or `-- --demo` for an offline session. See the [Rust guide](rust/README.md)
for connection options, seven workspaces and guarded start, stop and restart.
For an installed release, keep both executables in the same directory.
Run `service-lasso-tui --rust` for local Core or `service-lasso-tui --rust --demo`
for offline exploration. The launcher checks the Rust binary against its build
digest. Use `service-lasso-tui --go` for profiles, remote login and Go-only tools.

## Overview

The compatibility client is a Go binary built from `cmd/service-lasso-tui` with a single
Bubble Tea entry point. It is an attached operator tool: it is not a Core managed
service and must not be autostarted by Core.

The client speaks Core's operator/v2 contract for discovery, reads, mutations,
reconciliation and managed terminal sessions. The only non-v2 routes it calls
are the pinned-release check and install routes under
`/api/services/<id>/pinned-release/`. There is no compatibility switch and no
legacy operator path; for example, `--compat-v1` is not a defined flag and is
rejected.

Implemented views cover the stack, service details, graph, variables, endpoints,
health history, history, inbox, queue, audit, logs, lifecycle, config, setup,
declared actions, updates, removal, metadata, fleet, recovery, operational
terminal sessions, themes, and the read-only Admin projections (Security, MCP,
Network, Installed, Routes, Telemetry, Secrets Broker, Catalog, Register and Instances).
Guarded lifecycle, config, setup, declared-action, update, removal, fleet,
recovery and catalog mutations use Core's preview and confirmation contract.
Direct metadata, inbox and queue review actions use a fresh Core read and an
explicit in-app review step. See the
[capability matrix](docs/capability-matrix.md) for the current per-capability
routes and E2E coverage, and the [parity matrix](docs/parity-matrix.md) for the
comparison with the CLI and Service Admin.

Platforms: Windows x64, Linux x64/arm64, macOS x64/arm64. Release binaries are
built with Go 1.26, which requires **macOS 12 or later**.

## Quick start

The quickest way to try the TUI is from a Service Lasso Core checkout, which
ships this TUI and opens it already connected:

```sh
git clone https://github.com/service-lasso/service-lasso
cd service-lasso
npm ci
npm start          # keep this running
npm run tui        # in a second terminal, same folder
```

See [Core's Quick start](https://github.com/service-lasso/service-lasso#quick-start).

To install the TUI on its own, use a release from
[GitHub Releases](https://github.com/service-lasso/service-lasso-tui/releases).
Stable assets are named `service-lasso-tui-<version>-<platform>`, where
`<platform>` is one of `win32-amd64` (zip with `service-lasso-tui.exe`),
`linux-amd64`, `linux-arm64`, `darwin-amd64` or `darwin-arm64` (tar.gz with
`service-lasso-tui`). Each release also publishes `SHA256SUMS.txt` and a stamped
`service.json`.

```sh
# Linux/macOS release archive
tar -xzf service-lasso-tui-<version>-linux-amd64.tar.gz
./service-lasso-tui --version
```

On Windows, extract `service-lasso-tui-<version>-win32-amd64.zip` and run
`service-lasso-tui.exe --version`.

Connect to a local runtime, using an environment variable for the credential
(never put a token in a command-line argument):

```powershell
$env:SERVICE_LASSO_API_TOKEN = '<local operator token>'
service-lasso-tui --api http://127.0.0.1:17883 --token-env SERVICE_LASSO_API_TOKEN
```

From source, use `go run ./cmd/service-lasso-tui --api http://127.0.0.1:17883`.

The command-line flags are:

| Flag | Meaning |
|---|---|
| `--version` | Print release version and full commit, then exit without Core or a terminal (`dev` for source builds). |
| `--api <url>` | Service Lasso runtime API base URL (HTTP or HTTPS). |
| `--connect` | Confirm a runtime target and log in interactively. Needs a terminal. |
| `--connections <file>` | Connection profile configuration file. |
| `--profile <name>` | Configured connection profile to use. |
| `--token-env <name>` | Environment variable that holds the credential. |
| `--theme <name>` | Colour theme: `default`, `light` or `high-contrast`. |

Target and profile precedence is flags, then `SERVICE_LASSO_API_URL`,
`SERVICE_LASSO_API_PROFILE` and `SERVICE_LASSO_CONNECTIONS_CONFIG`, then the
selected profile, then the loopback default `http://127.0.0.1:17883`.
`--token-env` (or `SERVICE_LASSO_API_TOKEN_ENV`) names the credential environment
variable, defaulting to `SERVICE_LASSO_API_TOKEN`. `--connect` pre-fills the
target from `--api` or `SERVICE_LASSO_API_URL`. `NO_COLOR` disables styling.
Invalid input exits 2; an unreachable Core exits 1.

For more than one runtime, pass a metadata-only profile file with
`--connections <file> --profile <name>`. Each profile has `url` and `tokenEnv`
fields, may declare `authMode`, `scopes` and `theme`, and never stores the
credential. At L1 Instances, `Alt+C` cycles configured profiles even when Core
does not expose an instance inventory. Switching starts at L1 Stack for the new
profile. A submission-uncertain request or blocked storage custody prevents a
connection switch; the original durable operation record is retained. Theme
precedence is `--theme` > selected profile key > top-level file key > `default`;
`NO_COLOR` overrides every theme. Passing `--theme` with a connection file
updates that selection in the selected profile (or the top-level key when the
profile is not stored), preserving other keys and file permissions and never
writing a credential.

## Views and keys

L1 uses Left/Right and 1–6 for Stack, Fleet, Activity, Catalog, Admin and
Instances. Up/Down selects rows; Enter opens one item at L2. At L2, Left/Right
and section letters stay within that item, digits do not navigate, and Enter
opens a focused L3 task. Escape returns one level with the original selection.
The breadcrumb, current tab strip and footer identify that scope. `?` opens
Help, `:` or Ctrl+K opens the palette, `q` quits and Ctrl+C interrupts at every
level. Palette results show destination breadcrumbs. Use Ctrl+V or paste for
literal reserved characters. `f` filters and `n` pages where the current section
supports them. Configured-profile cycling is local to L1 Instances (`Alt+C`).

| View | Keys and behavior |
|---|---|
| Stack (`overview`) | Select a service and Enter opens its L2 Overview. `F` favorites; `f` service filter; `Space` pause/resume refresh; `F5`/`Ctrl+R` refresh. |
| Service sections (`detail`) | `o` Overview; `d` Dependencies; `t` Terminal (Enter attaches); `a` Actions; `l` Logs; `c` Config; `s` Setup; `u` Updates; `m` Metadata; `r` Recovery; `b` Backups; `e` Endpoints; `h` Health; `i` History. Left/Right cycles only this service’s sections. |
| Graph | Read-only dependency graph groups with layout labels; `n` next page. |
| Variables | Read-only variables; `f` cycles scope filters; `n` next page. |
| Endpoints | Read-only service endpoints; `n` next page. |
| Lifecycle | `Enter` opens a typed-confirmation preview for the selected capability (install, configure, start, stop, restart or reload); Escape returns from the task to Actions, then to Stack. For `@tui`/`@cli`, the final `Check new releases` row opens pinned release. |
| Metadata | `Enter` edits the favorite (row 0) or layout (row 1), with an in-app review before the direct submission. |
| Config | Grouped tree with value, type, staged marker and Core constraints. `Enter` edits the selected field or catalog; `E` opens admitted scalar fields as YAML in `$EDITOR`; `Ctrl+S` reviews staged changes. In the editor: `Tab`/`Shift+Tab` next/previous field; `Alt+Enter` stages and returns to the tree; `Alt+F` choose field; `Alt+K` choose catalog; `Alt+D` remove entry; `Alt+U` unset; `Alt+S`/`Alt+T`/`Alt+R` cycle catalog slot/target/source; `Enter` (or `Ctrl+S`) reviews all changes as a diff; type Core's exact phrase to apply. |
| List filter | `/` opens a scoped fuzzy filter on loaded rows, with highlights and matching/total count. `Enter` accepts. Focused `Esc` clears and restores the list and selected row; accepted L2 `Esc` returns to L1. Reopen with `/`, then `Esc`, to clear while staying in L2. Focused letters and symbols are text. |
| Stack Graph / Dependencies | `[`/`]` switches Stack Services/Graph peers. The graph derives dependency order from admitted edges, uses current Core runtime order to break ties, marks cycles/shared dependencies and labels unknown state. `Enter` opens a present service; `Esc` restores the Graph row. Service `d` shows Depends on / Dependents with Core edge state. |
| Config history | `b` opens the Backups section with a paged, content-free backup list and closed drift summary; `Enter` reads a bounded redacted diff (`+`/`-` markers, `[truncated]` disclosure); `B` previews a restore and requires Core's exact displayed phrase (bare Enter or Esc sends nothing) before exactly one idempotent execute, then tracks the durable operation and refreshes Config and history. `n` next page; `c` returns to Config. Cores without the routes report that config history is unsupported. |
| Setup | `Enter` edits the selected setup step; `Ctrl+F` toggles force and `Alt+M` includes manual steps; `Enter` previews; type Core's exact phrase to run. |
| Actions (`declared_actions`) | `Enter` edits the selected action; `Alt+PgUp`/`Alt+PgDn` inspect the admitted declaration; `Alt+Home` or `Esc` returns to selection; `F5`/`Ctrl+R` refreshes; type Core's exact phrase to run. |
| Updates | `Enter` on Check updates, Download update or Install update; each guarded mutation uses Core's preview and typed confirmation phrase. |
| Health | Read-only health history; `f` cycles status filters; `n` next page. |
| History | Read-only operation history; `f` cycles kind filters; `n` next page. |
| Inbox | `Enter` marks the selected row read after an in-app review; `m` chooses mark read and `H` chooses visibility change on the selected Activity item; `f` filters; `n` next page. |
| Queue | `Enter` executes the selected open row's plan after preview and typed confirmation; `P` chooses a plan, `K` acknowledges and `Y` defers on the selected Activity item; `f` filters; `n` next page. |
| Audit | Read-only audit rows; `f` cycles status filters; `n` next page. |
| Logs | `/` opens log search; `f` cycles stream filters; `Enter` applies the literal query; `Esc` retains the previous query; `n` continues only the admitted snapshot. |
| Removal | `Enter` opens the retain-data removal preview; type Core's exact phrase to remove; `Esc` declines without executing. Removal requires a stopped, unprotected service without dependents. |
| Fleet | Select a row and Enter opens its L2 item; Enter opens the local task; type Core's exact phrase. Targets are ordered and read back from Core. Against a Core with the extended runtime projection (`actions=extended`) Fleet also lists **Reload runtime** and **Automatic startup: on/off** (previews the opposite of the persisted value); older Cores show only Start all and Stop all. |
| Recovery | `Enter` runs the guarded recovery doctor for the selected service after typed confirmation; `n` pages the redacted recovery history. |
| Security | Read-only actor policy, effective grants and permission catalogue; `F5`/`Ctrl+R` refreshes; `n` next page. |
| MCP | Read-only MCP transport, tools and resources; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Network | Read-only network projections; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Installed | Read-only installed projection; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Routes | Read-only route intentions and status; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Telemetry | Read-only telemetry export and request metrics; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Secrets Broker | Read-only managed references, providers, namespaces, status and consuming services; never requests or renders a secret value; `F5`/`Ctrl+R` refreshes; `n` next page. |
| Catalog | L1 Enter opens the selected package; L2 Enter reads install availability, reviews the release, source, target service and archive SHA-256, then requires the exact displayed phrase before one execute; `Esc` declines. A confirmed install tracks Core's durable operation and refreshes Catalog and Installed after it settles. |
| Register | Lists Core's approved release repositories. Select a repository, enter the tag, expected 40-hex commit and 64-hex manifest SHA-256, then `Enter` previews the server-resolved target service; type the exact displayed phrase to execute once; `Esc` declines and sends nothing. Tracks Core's durable operation and refreshes Installed and Services. A Core without the registration routes shows registration as unsupported. |
| Instances | L1 Enter opens the selected instance; L2 Enter opens its confirmation task; L3 Enter switches the session to the selected local instance only when an existing connection profile names that same loopback origin; the switch uses that profile's own credential. Rows without a loopback endpoint, without a matching profile, or with more than one matching profile (unless the current profile is one of them) stay visible and unselectable with the reason. No token or instance origin is saved. |

Config apply, declared action run, the Inbox/Queue review actions, queue plan execute and catalog install run against Core develop and are driven end to end by the shipped-path E2E. A Core that does not advertise a capability shows it as unavailable. See [queue plan execute](docs/capability-matrix.md#queue-plan-execute-core-2133-tui-236).

Guarded mutations use Core's preview, not a client-composed confirmation. The TUI
reads availability and a server-issued preview, displays the reported targets and
effects, and requires the operator to type the exact Core confirmation phrase
(for example the displayed `confirm ...` phrase). The phrase is never pre-filled
or weakened; `Esc` declines and sends no execute. A confirmed action sends one
frozen, idempotent request and follows the durable operation readback without
replaying after reconnect, refresh, navigation or profile switching. When an
operation advertises cancellation, `c` opens the cancellation review and `y`
confirms it; `x` clears only a settled operation.

Pinned release is the exception with a client-displayed phrase. For `@tui` and
`@cli`, select the `Check new releases` row in Lifecycle and type the exact
phrase `install <service> <candidateTag>` (for example
`install @tui 2026.12.10-59b1a9b`). The complete tag and service are shown before
dispatch, and changing the phrasing does nothing.

The managed terminal is available from Service Details with `t`. It attaches
read-only. `F2` requests input and process resize authority, then `Enter`
confirms it; `F2` returns to read-only mode. `Ctrl+]` detaches without stopping
the service. Terminal attachment requires a local Core connection.

## Safety model

- **operator/v2 operator data.** Discovery, reads, mutations, reconciliation and
  managed terminal sessions use Core's operator/v2 contract. Only pinned-release
  check/install use `/api/services/<id>/pinned-release/`.
- **Closed DTO decoding with bounded bodies and strings.** operator/v2 requests
  and responses are decoded into closed DTOs with fixed body limits (64 KiB
  request, 256 KiB response, 8 KiB error and 4 KiB reconciliation context) and
  field-level length, enum and relationship validation. Non-2xx bodies are not
  rendered as data.
- **Typed confirmations and durable readback.** Every guarded mutation requires
  its exact displayed confirmation phrase. operator/v2 preview actions send one
  frozen, idempotent request and follow the durable operation; pinned release
  verifies the complete service and tag before using the pinned-release routes.
  A displayed preview is not a completed mutation. A missing, stale or failed
  read stays visibly unavailable rather than becoming empty success.
- **Redaction.** Service, log, payload, error and terminal text is escaped at the
  rendering boundary. The Secrets Broker never requests or renders a secret
  value. Authentication and permission denials render only a safe message, not
  response bodies. Metadata-only reconciliation records never contain a
  credential, confirmation phrase, preview, request body or idempotency key.
- **No token printing or credential persistence.** The token is sent only as
  `x-service-lasso-admin-token` for the explicit local-admin mode or as a bearer
  credential for `oauth-bearer`; it is never rendered or logged. A non-loopback
  profile must explicitly declare `"authMode":"oauth-bearer"`, include the
  `service-lasso:read` scope and use HTTPS. A token-bearing non-loopback HTTP
  target, an implicit local-admin remote profile, or a missing read scope is
  rejected before the credential environment variable is read or an HTTP
  connection is opened. Redirects are not followed and standard TLS verification
  remains enabled. Use a process environment or an operator-managed secret
  launcher, never a command-line token.

## Testing

Run the Go test and vet suites:

```sh
go test ./...
go vet ./...
```

The local real-Core E2E suite builds an exact Core revision, starts a private
loopback runtime, and drives the compiled TUI through POSIX PTYs on Linux/macOS
and the pinned ConPTY helper on Windows:

Clone Core and the TUI side by side, install Core's dependencies, and run the
suite. It uses the sibling `service-lasso` checkout at its current commit:

```sh
git clone https://github.com/service-lasso/service-lasso
git clone https://github.com/service-lasso/service-lasso-tui
(cd service-lasso && npm ci)
cd service-lasso-tui && node scripts/run-local-e2e.mjs
```

The Core clone must be fresh (clean, no build output) for each run. Pass
`--core-dir`, `--expected-core-revision` or `--suite` to override the defaults.

Use `--suite v2`, `forms`, `cancel`, `parity`, `fleet`, `admin` or `terminal` to
run one journey group. See [the local E2E guide](docs/local-e2e.md) and
[platform setup and evidence](docs/local-e2e-platforms.md). The scripts cover the
overview/global reads, typed Config/Setup/Declared Actions/Updates/Removal forms,
setup and lifecycle readback, cancellation, live graph/variables/endpoints/
health/history/inbox/queue/audit/metadata projections, fleet start/stop/reload/autostart and the
recovery doctor, the Admin projections, and managed terminal read-only and input
journeys.

CI runs `go test` and a build on Linux, Windows and macOS, cross-compiles all
release targets, and validates `service.json`. The local E2E workflow runs source
contract tests on Ubuntu and the ordinary real-Core operator journeys on Linux,
Windows ConPTY and macOS. A confirmed action is accepted only when Core returns
its durable operation; the suites never treat a rendered screen as proof.

## Releases

Stable releases are published by `.github/workflows/release-scoped-main.yml` on every push to `main`. It runs `go test` and a terminal smoke check on Windows, Linux and macOS, then builds plain Go binaries for win32-amd64 (zip), linux-amd64/arm64 and darwin-amd64/arm64 (tar.gz), stamps and validates `service.json`, writes `SHA256SUMS.txt`, verifies checksums and archive contents, and publishes a GitHub release marked Latest. Candidate prereleases (`candidate-<version>`) come from `.github/workflows/release.yml`, run manually from `develop` with the same build steps.

## Interactive connection and login

Run `service-lasso-tui --connect` in a terminal to choose a runtime without an
implicit default connection. `--api` or `SERVICE_LASSO_API_URL` can prefill the
target. Edit the URL, press Enter to review the exact target, then Enter again to
enter a masked credential. Local admin mode accepts loopback targets; Tab
explicitly selects OAuth bearer mode for a remote HTTPS runtime using the
existing operator read admission contract. Actual server entitlements govern
available actions.

Enter authenticates against real operator discovery and reconciliation context.
Rejected credentials show a safe error and allow retry. Esc clears the credential
and returns to target editing; Ctrl+U clears the edited field; Ctrl+C exits.
Credentials are held only in memory for the session. On a real terminal, a
missing selected-profile credential or rejected login also opens setup. Existing
noninteractive configuration failures remain failures rather than prompting.

## Provider manifest

Root `service.json` is the source template for the on-demand `@tui` provider,
following the same convention as the Service Lasso template services. Every
stable and candidate release publishes a stamped `service.json` beside the
archives: `scripts/stamp-service-json.mjs` sets the release version and exact
tag, concrete archive names and download URLs, each archive's SHA-256 and a
`SHA256SUMS.txt` checksum reference, and the manifest itself is listed in
`SHA256SUMS.txt`. CI and both release workflows validate the template and the
stamped manifest with Core's `validateServiceManifest`
(`scripts/validate-service-json.mjs`). Consumers install that manifest and
launch its executable on demand with an attached terminal; no Go toolchain or
daemon is needed.

Platform keys are `win32-x64`, `linux-x64`, `linux-arm64`, `darwin-arm64` and
`darwin-x64`. Each maps one exact archive, executable and SHA-256. Unsupported
architectures have no fallback.

## Log search and metadata

See [the keyboard search guide](docs/operator-log-search.md) for v2 log search and
[operator metadata](docs/operator-metadata.md) for the metadata cache, local
favorites filtering and graph layout labels.

## Test the TUI's own release update

The Linux terminal test builds this TUI and drives Stack → Actions → Check new
releases against Core's disposable full default stack. It cancels the first
confirmation, then confirms the exact newer release and verifies the activated
binary and five healthy daemons in the same Core generation. Core supplies the
private local session after the test workspace completes onboarding.

Use a built Core checkout containing `scripts/pinned-release-e2e-stack.mjs` and
its exact commit. Install `scripts/requirements-pinned-release-pty.txt` into your
Python virtual environment, then run:

```sh
node scripts/run-pinned-release-e2e.mjs \
  --core-dir /absolute/path/to/service-lasso \
  --expected-core-revision FULL_CORE_COMMIT \
  --output-dir /tmp/tui-pinned-release-proof \
  --python /absolute/path/to/venv/bin/python \
  --go /absolute/path/to/go
```

The output directory must be new. It retains the compiled test client, safe
confirmation/result screens and `receipt.json`. The test downloads real public
release assets and closes its owned Core stack. It reports source integration
evidence for the compiled client and the exact Core revision.

## History

The sections below describe earlier compatibility and Windows acceptance work.
They are retained for history and are not the current supported feature set.
The previous capability matrix is preserved at
[the historical capability matrix](docs/history/capability-matrix-history.md).

### Direct Windows Core read acceptance

Issue #13 provides a Windows-only direct read acceptance probe for the current
source binary. It pins Core `develop` to
`d9e2ae799244317940c862fe1261dfd22b7bdda1`, builds the TUI in a disposable
directory, starts that Core source on a loopback port chosen by the OS, and
drives the binary through ConPTY. It checks the connected dashboard, `d`, `?`,
`q`, and a separate unavailable API launch. It creates no managed service,
permanent runtime state, or credentials.

From a clean worktree at that Core revision, install the pinned ConPTY helper
and its Core dependencies, then run:

```powershell
python -m pip install --require-hashes --only-binary=:all: --no-deps -r scripts/requirements-conpty.txt
npm ci --prefix <path-to-pinned-core>
$env:GOFLAGS = ""
$env:GOWORK = "off"
node scripts/verify-real-core-conpty.mjs --core-root <path-to-pinned-core>
```

The probe refuses to label evidence `win32-amd64` unless the Windows host, Node
process, and Python/ConPTY helper each report AMD64. This remains a local
direct-only check: bounded Windows CI can prepare the pinned source but its
dependency installation changes that checkout, so it cannot satisfy the
probe's exact clean-Core precondition without weakening the evidence boundary.
The probe refuses ambient Go build flags and requires `GOWORK=off`; it runs the
same clean-source admission gate as CI, builds with readonly module resolution
and VCS metadata enabled, then verifies the executable's revision and clean
VCS flag before ConPTY starts it.
The result is a closed-schema, direct-read record.

### Exact Windows candidate-asset acceptance

Issue #6 also has a bounded Windows-only probe for the published prerelease
candidate `2026.9.30-97fafb0`. It downloads only that candidate's manifest and
Windows archive, verifies their pinned SHA-256 values, checks the extracted
`service-lasso-tui.exe` path, and drives the extracted executable through
ConPTY. The probe starts a disposable loopback Core read surface only after an
unavailable launch, then proves the connected dashboard, `d`, `?`, `q`, and a
50-column ConPTY resize. It does not provide a token or issue lifecycle,
authentication, staging, release, or deployment mutations.

From a Core checkout at `10e4d72b75c66977ad1dd629991a27443ffc0fd3`:

```powershell
node scripts/verify-release-asset-conpty.mjs --core-root <path-to-pinned-core>
```

The preflight clones the supplied exact Core source into a temporary isolated
checkout, runs `npm ci` and `npm run build` there, and starts that source-built
runtime only after its required `dist/server/index.js` exists. Its record is
labelled `direct-release-asset-source-built-core-conpty-read`; it is not a
packaged-Core claim. Packaged-Core mode is unavailable until a separate
installed-package contract binds package identity and digest before runtime
startup.

If that preflight fails, its closed record includes `stage:
"core-runtime-preflight"` and a safe `reason` category only. The categories
identify the failed boundary (source identity, clone, isolated checkout or
identity, dependency install, build, runtime dist, or packaged runtime) without
including command output, paths, environment values, or credentials.

The output is a closed-schema direct release-asset read record.

When the owned Windows terminal closes during startup, the helper records its
observed exit category. Numeric codes one and two are retained as
`terminal_exit_code_1` and `terminal_exit_code_2`, neither of which infers an
application failure location.
For the CI-only unavailable-state probe, the TUI receives a fresh private
nonce and may return a framed marker after its API-client setup or Bubble Tea
`Program.Run` error path. The helper accepts only a matching nonce and one of
the documented boundary categories, discards terminal text in memory, and
records no nonce or error text. A missing or untrusted marker remains
`unclassified`. Typed API configuration errors distinguish invalid URL,
scheme, userinfo, query or fragment, and insecure token transport without
recording the supplied URL or token.

When the Windows unavailable-state ConPTY probe is narrowed to constructor
classification, it first launches the newly built, held executable directly
with a deliberately invalid URL. It requires exit code 2 and an exact
`api_url_invalid` marker whose commit and SHA-256 match the held executable,
then carries that same held identity into ConPTY. The closed result records
only the direct outcome and candidate identity; it never records the nonce,
URL, terminal text, or raw error.

See [the runtime API contract](docs/runtime-api-contract.md), [the Core
integration and release contract](docs/core-integration-contract.md), and [the framework
decision](docs/framework-decision.md).

### Level-scoped keyboard navigation

The breadcrumb identifies L1 views, L2 item sections, or an L3 task. At L1,
Left/Right and 1–6 switch Stack, Fleet, Activity, Catalog, Admin, Instances;
Up/Down selects rows and Enter opens the item. At L2, Left/Right and the
visible section letters stay within that item; digits do not navigate.
Enter opens the focused task. Uppercase L in any service section opens guarded
Reload with Core's exact typed phrase. S/X/R/D select Start/Stop/Restart/Remove.
From a Stack row these shortcuts select the named service action at L2, then
Enter opens its guarded L3 preview. On Fleet, A/Z/W/O/U select Start all, Stop all,
Restart all, Reload runtime and Autostart at L2. Enter reviews the guarded task.
Escape returns one level with the same selection.
Only the current level's tabs are shown. `?` opens Help, `:` or Ctrl+K opens the
palette, `q` quits and Ctrl+C interrupts at every level. The palette shows the
destination breadcrumb and can jump levels. In text tasks, Ctrl+V quotes the
next reserved character; bracketed paste remains literal.

At L1/L2, F5 or Ctrl+R refreshes the current read.
Config Backups uses B for guarded Restore and refresh preserves its subtab and row.
Footers wrap complete scoped key/label groups and omit unavailable continuation keys.

### Service Logs

Logs follows the selected service every second and retains up to 10,000 admitted
rows. Enter focuses the viewer at L3. Its controls stay within Logs.

| Key | Viewer action |
| --- | --- |
| `f` | Pause or resume follow |
| `/` | Search the loaded rows and highlight every occurrence |
| `n` / `N` | Next or previous occurrence |
| `w` | Toggle line wrapping |
| `T` | Toggle timestamps |
| `s` | Cycle all, stdout and stderr |
| `g` / `G` | Jump to the top and pause, or jump to the tail and follow |
| `y` | Request a copy of the selected redacted line through OSC 52 |
| Esc | Return to L2 Logs and restore the previous selected row |

Arrow and page keys pause follow while reading. Escape from the inline search
discards an uncommitted query and returns to L2. At L2, `/` retains the existing
Core-backed source search. Older cursor pages remain in their original snapshot.

When the newest read has no provable overlap with the retained tail, the viewer
marks a gap and shows a new segment. Lossless forward continuation is tracked in
[Core #2153](https://github.com/service-lasso/service-lasso/issues/2153).

### Shortcut changes

Lowercase letters choose service sections. Uppercase letters choose actions on
the selected service or Activity item. The first keys notice is acknowledged by
navigation and remembered in the metadata-only TUI preferences file. Help includes
this mapping for later reference.

| Scope | Keys | Result |
|---|---|---|
| L1 | Left/Right, 1–6 | Switch the six root views |
| L2 service | o a l c b s u t r | Overview, Actions, Logs, Config, Backups, Setup, Updates, Terminal, Recovery |
| L2 service | d e v h i m | Dependencies, Endpoints, Variables, Health, History, Metadata |
| Stack row, L2 service | S X R L D | Start, Stop, Restart, Reload, Remove through Core preview and typed confirmation |
| Selected service / retained operation | C | Review cancellation of the exact running operation |
| Fleet | A Z W O U | Start all, Stop all, Restart all, Reload runtime, Autostart |
| Activity Inbox | m H | Review mark-read or hide/show |
| Activity Queue | P K Y | Review plan execution, acknowledgement or defer |
| Stack | * | Toggle favorite with the observed metadata revision |
| L1/L2 | F5, Ctrl+R | Refresh the current read |
| Backups or its diff | B | Preview guarded restore |

Restart all first previews and confirms Stop all. Once Core's durable readback
reports success, Enter loads a fresh Start all preview with a separate phrase.
Escape cancels the remaining sequence and retains the completed operation result.
Lifecycle and declared actions share the service Actions list. Pinned client
release checks retain their separate install verification.

## Config tree and external YAML editor

`E` opens only admitted editable scalar fields in the executable named by
`EDITOR`. Optional fields use YAML `null` for an admitted unset; every projected
key must remain present. Invalid YAML, unknown selectors and invalid typed values
stay local. Saving valid changes opens the same diff, exact Core confirmation,
single execute and durable operation readback as the field editor. File,
template and root collections stay in their existing typed editors; staged
collection changes are retained when editing scalar YAML. Esc never applies an
unconfirmed change. Quitting with staged changes requires the existing discard
review.

Logs retain their L2 Core source-search owner. Inside the focused L3 viewer,
`/` performs local fuzzy search with matched-character highlights and a
matching/total row count; `n`/`N` navigate matches. The palette also reports its
fuzzy result count and highlights visible matching label characters.
