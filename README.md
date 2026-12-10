# Service Lasso TUI

Keyboard-first terminal operator interface for the Service Lasso runtime API.

## Status

The GA release is an early operator TUI: Stack Monitor, service details, logs,
lifecycle with preview/confirm/readback, guarded service reload and
retain-data removal, and typed Config, Setup, Declared Actions, Updates and
Removal forms. It does not yet have every planned read
view, and several read views (graph, variables, endpoints, history, inbox,
queue, audit) show data only when Core populates them. See the
[parity matrix](docs/parity-matrix.md) for the full comparison with the CLI and
Service Admin and the prioritised gap list.

On develop, `?` opens contextual keyboard help in read views; `Esc` closes it.
`Ctrl+K` or `:` opens fuzzy view/service navigation: type to filter, use arrows
and Enter to open a read view, or Esc to cancel. Services come from the loaded
service list; the palette never runs an action directly.
Source and future release builds also support `--version`.
`--theme default|light|high-contrast` selects the operator palette; `NO_COLOR`
always forces monochrome.

On develop, the palette also opens read-only Secrets Broker, Catalog and
Instances views. Secrets Broker lists managed references, providers,
namespaces, status and consuming services; it never requests or renders a secret
value. Catalog lists approved packages and their installed state. Select a
package and press Enter to read availability, review the release, source,
target service and archive SHA-256, then type the exact displayed phrase to
execute once. Declining with Esc sends no execute; a confirmed install tracks
Core's durable operation and refreshes Catalog and Installed after it settles.
Instances lists local runtimes; selecting one switches the session only when an
existing connection profile names that same loopback origin, and the switch uses
that profile's own credential. A selectable row names the profile it will use.
Rows without a loopback endpoint, without a matching configured profile, or
with more than one matching profile (unless the current profile is one of them)
stay visible and unselectable with the reason; no token or instance origin is
saved.
`--theme default|light|high-contrast` selects the operator palette; `NO_COLOR`
always forces monochrome.

With a Core runtime that provides the operator/v2 terminal contract, open
Service Details and press `t` to attach read-only. Press `F2` to review enabling
input and process resize, then press Enter to confirm. `F2` returns to
read-only mode. `Ctrl+]` detaches without stopping the service. Terminal
attachment requires a local Core connection.

Platforms: Windows x64, Linux x64/arm64, macOS x64/arm64. The binaries are built
with Go 1.26, which requires **macOS 12 or later**.

## Run

```powershell
$env:SERVICE_LASSO_API_TOKEN = '<local operator token>'
service-lasso-tui --api http://127.0.0.1:17883
# from source:
go run ./cmd/service-lasso-tui --api http://127.0.0.1:17883
```

The TUI speaks only Core's operator/v2 contract. The pinned-release check and
install for `@tui`/`@cli` use Core's `/api/services/<id>/pinned-release` routes;
installing a candidate requires typing the exact phrase
`install <service> <candidateTag>` (for example `install @tui 2026.12.10-59b1a9b`).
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

There is no `--compat-v1` flag (or any other compatibility switch); passing it
prints `flag provided but not defined: -compat-v1` and exits 2.
`SERVICE_LASSO_API_URL` pre-fills the target for `--connect`,
`SERVICE_LASSO_API_TOKEN` supplies the default local-admin credential, and
`NO_COLOR` disables styling. Bad input exits 2 (for example
`--api ftp://x` or `--theme purple`); an unreachable Core exits 1.

The binary is the plain operator TUI: one Go entry point
(`cmd/service-lasso-tui`) with no native-owner or Core-entry build variant.
See the [capability matrix](docs/capability-matrix.md) and
[read-only declared action inspection](docs/declared-action-inspection.md).

Use `j`/`k` or the arrow keys to select a service, `Enter` for details, `r` to
refresh, and `q` to quit. On the Stack or service detail screen, `a` opens the
lifecycle actions: install, config, start, stop, restart and reload when Core
advertises them. `L` opens lifecycle with the Reload row selected, and `d` opens
the removal form for the selected service. `R` opens recovery, `l` opens logs
and `t` attaches the managed terminal.

The TUI first reads Core availability and a server-issued preview showing the
reported targets and effects. It then requires the operator to type the exact
Core confirmation phrase; the phrase is never pre-filled or weakened. Esc
declines and sends no execute. A confirmed action sends one frozen, idempotent
request and follows the durable operation readback without replaying after
reconnect, refresh, navigation, or profile switching. Reload requires a declared
`actions.reload` and a running service. Service removal requires a stopped,
unprotected service without dependents; it detaches the registration into Core's
private retained-data custody, and the TUI returns to a fresh Services read after
success. On Windows Core reports `platform_unsupported`, and the TUI shows that
reason without attempting execute. `c` asks Core to cancel only when the
operation explicitly advertises cancellation support.

The TUI retains a locally protected, metadata-only reconciliation record only
when Core supplies a validated opaque actor/client/instance context for that
accepted operation. The client admits only the reviewed server-issued
reconciliation-context endpoint. The historically qualified Core2633 runtime
pin lacks that endpoint, so persistent restoration remains unavailable with
that runtime. The client never derives authority from a URL, profile, or credential.
It never saves a credential, confirmation phrase, preview, request body, or
idempotency key. A changed profile or actor binding leaves the operation
unread and unreplayed.

`SERVICE_LASSO_API_TOKEN` is sent only as Core's
`x-service-lasso-admin-token` request header for the default explicit
`local-admin` mode and is never rendered or logged. A remote durable-operation
profile must explicitly set `"authMode":"oauth-bearer"` and declare
`"scopes":["service-lasso:read","service-lasso:lifecycle:write"]`; its
token is then sent as a bearer credential. Existing profiles never change auth
mode implicitly. A non-loopback profile that omits either declaration, uses
`local-admin`, or lacks a required scope is rejected before the TUI reads its
credential environment variable or opens an HTTP connection. Omitted mode
continues to select `local-admin` only for loopback URLs. These client checks
do not validate OAuth credentials or permissions; Core does that for every
request.
Use a process environment or an operator-managed secret launcher; do not put a
token in a command-line argument.

For more than one runtime, pass a metadata-only profile file with
`--connections <file> --profile <name>`. Each profile has a `url` and
`tokenEnv` field. The TUI reads the named environment variable when it connects;
it never saves the credential in the profile file. The same metadata-only file
may carry an optional `theme` key, at the top level or on a profile. Theme
precedence is `--theme` > selected profile key > top-level key > `default`;
`NO_COLOR` overrides every theme. Passing `--theme` with a connection file
updates that selection in the selected profile (or the top-level key when the
profile is not stored), preserving other keys and file permissions and never
writing a credential. Press `p` to switch between configured profiles. Switching clears the current dashboard context, but keeps
an accepted or submission-uncertain durable operation in memory so its opaque
ID cannot be lost or resubmitted. Core context is required before that record
can survive a process restart.

The executable is an attached terminal operator tool. It is not a Core managed
service and must not be autostarted by Core.

## Direct Windows Core read acceptance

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

## Exact Windows candidate-asset acceptance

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

## Releases

Stable releases are published by `.github/workflows/release-scoped-main.yml` on every push to `main`. It runs `go test` and a terminal smoke check on Windows, Linux and macOS, then builds plain Go binaries for win32-amd64 (zip), linux-amd64/arm64 and darwin-amd64/arm64 (tar.gz), stamps and validates `service.json`, writes `SHA256SUMS.txt`, verifies checksums and archive contents, and publishes a GitHub release marked Latest. Candidate prereleases (`candidate-<version>`) come from `.github/workflows/release.yml`, run manually from `develop` with the same build steps.

## Log search and metadata

See [the keyboard search guide](docs/operator-log-search.md) for v2 log search and
[operator metadata](docs/operator-metadata.md) for the metadata cache, local
favorites filtering and graph layout labels.

## Fleet runtime actions

Open Fleet with `A` (Start all) or `Z` (Stop all), or use `:` and the command
palette. Every fleet row uses the same guarded flow: read the current runtime
availability, preview the exact targets, type the Core-issued confirmation
phrase, execute once with an idempotency key, then show the durable operation
readback. A displayed screen is never treated as proof of success.

Against a Core that supports the extended runtime projection (operator v2
`actions=extended`), Fleet also lists **Reload runtime** (`runtime_reload`) and
**Automatic startup: on/off** (`runtime_set_autostart`). The automatic startup
row previews the opposite of the current persisted value and refreshes the
availability projection after the operation settles. Against older Cores the
TUI retries the unchanged default projection once and shows only Start all and
Stop all. Unavailable and permission-denied rows remain visible with their
reason, and the same typed-confirmation and readback rules apply to all rows.

### Interactive connection and login

Run `service-lasso-tui --connect` in a terminal to choose a runtime without an
implicit default connection. The Core workspace launcher selects its own local
runtime first and opens this screen if none is selected. `--api` or
`SERVICE_LASSO_API_URL` can prefill the target. Edit the URL, press Enter to
review the exact target, then Enter again to enter a masked credential. Local
admin mode accepts loopback targets; Tab explicitly selects OAuth bearer mode
for a remote HTTPS runtime using the existing operator read admission contract.
Actual server entitlements govern available actions.

Enter authenticates against real operator discovery and reconciliation context.
Rejected credentials show a safe error and allow retry. Esc clears the credential
and returns to target editing; Ctrl+U clears the edited field; Ctrl+C exits.
Credentials are held only in memory for the session. On a real terminal, a
missing selected-profile credential or rejected login also opens setup. Existing
noninteractive configuration failures remain failures rather than prompting.

### Provider manifest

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

### Test the TUI's own release update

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
