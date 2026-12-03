# Service Lasso TUI

Keyboard-first terminal operator interface for the Service Lasso runtime API.

## Run

```powershell
$env:SERVICE_LASSO_API_TOKEN = '<local operator token>'
service-lasso-tui --api http://127.0.0.1:17883
# from source:
go run ./cmd/service-lasso-tui --api http://127.0.0.1:17883
```

The TUI speaks only Core's operator/v2 contract. The command-line flags are:

| Flag | Meaning |
|---|---|
| `--api <url>` | Service Lasso runtime API base URL (HTTP or HTTPS). |
| `--connect` | Confirm a runtime target and log in interactively. Needs a terminal. |
| `--connections <file>` | Connection profile configuration file. |
| `--profile <name>` | Configured connection profile to use. |
| `--token-env <name>` | Environment variable that holds the credential. |

There is no `--compat-v1` flag (or any other compatibility switch); passing it
prints `flag provided but not defined: -compat-v1` and exits 2. The historical
v1 compatibility client that older notes in `docs/` and some retained
historical native drivers in `scripts/` refer to is no longer part of the
command. `SERVICE_LASSO_API_URL` pre-fills the target for `--connect`,
`SERVICE_LASSO_API_TOKEN` supplies the default local-admin credential, and
`NO_COLOR` disables styling. Bad input exits 2 (for example
`--api ftp://x`); an unreachable Core exits 1.

No current release qualification is claimed. Source review, native ownership,
genuine installed Core/CLI/TUI inputs and direct Windows/Linux acceptance are
tracked in the [current capability matrix](docs/capability-matrix.md); see also
[read-only declared action inspection](docs/declared-action-inspection.md).

Use `j`/`k` or the arrow keys to select a service, `Enter` for details, `r` to
refresh, and `q` to quit. From a service detail, `i`, `c`, `s`, `x`, and `R`
request install, config, start, stop, and restart. The TUI first asks Core for
availability and a server-issued preview, then a visible `y` confirmation sends
one frozen, idempotent request. It follows the durable operation readback
without replaying after reconnect, refresh, navigation, or profile switching.
`reload` is shown as unavailable because Core does not provide it through the
durable operation contract. `z` asks Core to cancel only when that operation
explicitly advertises cancellation support.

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
it never saves the credential in the profile file. Press `p` to switch between
configured profiles. Switching clears the current dashboard context, but keeps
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
The result is a closed-schema, direct-read record. It is not evidence of
release asset qualification, lifecycle behavior, cross-platform support,
deployment, or GA.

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

On Windows, the probe resolves the candidate executable to an absolute path
before giving it to the constrained ConPTY child environment. Its native
receipt writer walks the configured temporary-base directory from a held volume
root, retaining each ancestor handle through the attempt; it does not admit a
complete mutable DOS base path in one operation. The root, parent, and
grandparent replacement checks are native fixtures. Attempt roots remain
retained evidence because owned, handle-relative removal is not implemented.

The output is a closed-schema direct release-asset read record. Linux and
macOS assets, authenticated reads, lifecycle operations, and independent
release review remain outside this evidence.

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
integration and release contract](docs/core-integration-contract.md), [the
Core-owned entry boundary](docs/core-entry-boundary.md), and [the framework
decision](docs/framework-decision.md).

## Scoped Windows/Linux candidate source

The separate `release-scoped.yml` entrypoint produces schema3 candidates for
Windows amd64 and Linux amd64 under the immutable owner policy. It requires
both actual native Core journeys and current-attempt provider proof before
publication. Exactly four public files retain the two original native archives,
`candidate-manifest.json` and `SHA256SUMS.txt`; sums contains only the two archives.
All four original files are held and independently verified through private
draft and final immutable public readback. Qualification and custody wrappers
are retained workflow evidence, not extra release assets.

The historical schema2 workflow retains its four targets, six public files and
four archive-only checksum rows. Darwin remains deferred for the scoped route.
Source implementation and fixture consistency are separate from native runtime
acceptance, actual publication, independent Core catalog admission and owner GA.
The current runtime pin's persistent/pending reconciliation gap remains open.

## Current log search source (author18; unrun)
The selected v2 log search query and query-bound read editor are now authored.
See [the keyboard search guide](docs/operator-log-search.md). Current Core v2
log issuance, source handles, tail/source rotation and genuine installed/native
acceptance remain missing or unproved; full issue1 delivery remains incomplete.

Selected v2 metadata cache, local favorites filtering and current graph layout labels are source-only behavior described in [operator metadata](docs/operator-metadata.md). The authentic server revision/all-writer producer and finite retained-cache owner remain missing; all new cases are UNRUN.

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

### Release-native provider manifest

Root `service.json` is the source template for the on-demand `@tui` provider.
The protected develop candidate producer emits its pinned `service.json` beside
the four prebuilt client archives, checksums and candidate provenance. Consumers
install that release manifest and launch its contained executable on demand with
an attached terminal; installation requires no Go toolchain or daemon.

Released platform keys are `win32-x64`, `linux-x64`, `darwin-arm64` and
`darwin-x64`. Each maps one exact archive, executable and SHA-256. Unsupported
architectures have no fallback. The source template's acquisition channel and
`{version}` archive placeholders are replaced by an exact immutable candidate tag
and concrete archive identities during packaging; only that pinned output is a
consumer deployment manifest. This source change does not publish a candidate.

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
