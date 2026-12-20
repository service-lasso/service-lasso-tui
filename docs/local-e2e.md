# Ordinary source TUI end-to-end checks

Run from a clean TUI checkout with the Go version in `go.mod`, Node22.23.2 and Python3 on Linux:

```sh
git clone https://github.com/service-lasso/service-lasso
git clone https://github.com/service-lasso/service-lasso-tui
(cd service-lasso && npm ci)
cd service-lasso-tui && node scripts/run-local-e2e.mjs
```

By default the runner targets the sibling `../service-lasso` checkout at its HEAD with `--suite all`; the Core clone must be clean and fresh (no build output) for each run, and `--core-dir`, `--expected-core-revision` and `--suite` still override these defaults. First install Core dependencies with `npm ci --ignore-scripts --no-audit --no-fund` in its isolated checkout. The selected Core checkout must have no pre-existing `dist` output; use a fresh owned checkout for each source-build run. The exact Core checkout must provide `scripts/operator-e2e-fixture.mjs`. The helper builds that revision, creates private isolated workspace/registry/auth state, starts a real loopback API on port0, and announces private connection and public provenance receipt paths. Override its path with `--core-fixture-helper`; specify an absolute Go binary with `--go`. The client runner owns the helper and sends `stop\n` in `finally`, waits for its actual exit, and checks that its credential file disappeared. The existing user runtime is never selected automatically. Output defaults to a new private temporary directory; `--output-dir` must name a fresh path.

The runner verifies the selected clean Core revision and builds the exact TUI with embedded VCS metadata. It owns the private backend fixture and always waits for its shutdown and credential removal. The valid local token stays in the private connection file and child environment. Public summaries retain outcome, provenance and token-leak checks.

`--suite all` is the default current operator suite. It runs the v2 overview/global read terminal probe and a separate five-form terminal probe. The latter creates deterministic service declarations inside the already-owned fixture services root, prepares them through Core, and requires successful typed Config, Setup, Declared Actions, Updates and Removal reads at 120x32 and 80x24. It confirms a safe setup operation and a declared `service_reload` by durable operation readback and the fixture's marker files. A disposable stopped fixture is removed through the TUI: the run asserts the Core preview targets/effects, declines once without an execute, then types the exact phrase, executes once, polls the durable operation, refreshes Services and verifies the service disappears from the services and installed projections. On Windows the removal form's `platform_unsupported` reason is shown and no execute is sent. The reload marker is checked by the runner; the removal fixture and Core's private custody directory are accounted for by the later fleet fixture. A missing route, rejected response, missing row or failed mutation fails the suite. Disabled update and excluded removal capabilities remain explicit unavailable outcomes. The shipped-path mode (`--suite shipped`, also in `all`) drives the Core #2128 writes through the terminal: it applies a typed config edit after a declined preview and the exact phrase (checking the new definition revision, saved value and backup), runs the payload-free `inspect-marker` declared action the same way, marks the seeded inbox row read and hides it, and defers then acknowledges the seeded queue row (whose plan draft appears first). It then seeds a planned queue row (`failed_check` → `service_restart`, or `blocked_start` → `service_start` when only start is runnable), previews and declines the plan, types the exact `confirm queue-plan-execute <hex>` phrase, executes once and checks the row is acknowledged and `operator.action.plan_execute` is audited, then releases the remediation process. Finally it installs `catalog-e2e-package` from the owned offline catalog that Core's fixture serves on loopback: a declined preview sends no execute, the typed phrase executes once and the Catalog reads the package back as installed. Each direct write is reviewed before one request is sent and confirmed by a fresh Core read. `--suite v2` retains the smaller overview/global-read smoke. The removed `--suite compat` is rejected before fixture startup.

The full suite also exercises cancellation, real operator projections and fleet
operations. The fleet mode verifies a declined preview and changed executable
cannot dispatch, actual dependency-ordered start and reverse stop, persistent
operation readback in a fresh terminal with no replay, and one confirmed doctor
run with redacted history. It records fleet process state at 120×32 and 80×24.

`--suite admin` runs the read-only Security, MCP, Network, Installed, Routes,
Telemetry, Secrets Broker, Catalog and Instances journeys on their own. The same
journeys run in `all`. They open each screen from the command palette at 120×32
and 80×24, require real Core projection reads and visible rows (or a real
source-unavailable state for Secrets Broker and Catalog), exercise Security
pagination and actor refusal, and scan terminal output for credentials and
private fixture values without retaining terminal frames. The admin journey only
reads the Catalog; the install runs in the shipped-path mode.

The managed terminal mode also runs on its own with `--suite terminal`. It
starts an isolated production Core generation from the same source-built
artifact and stages the digest-verified native helper and Echo service. The
driver verifies read-only and confirmed input, native viewport sizes at
120×32 and 80×24, detach with the service still running, sanitized rendering,
and final output after the child exits. Linux uses the session that Core
issues through the private launcher socket after fixture acknowledgement. No
manual token entry is required. It checks both runtime and credential cleanup. The driver retains only finite assertions, and discards the captured
terminal text in memory. The TUI's private frame writer similarly keeps only
write counts and a fixed error status for managed-terminal frames. Existing
local keyboard events retain their ordinary in-memory input provenance.

The terminal adapter for forms and fleet operations uses POSIX PTYs on Linux and macOS and the same pinned ConPTY helper as the v2 smoke on Windows. Each retains the actual child exit and transport cleanup observations.

Windows selects the ordinary ConPTY adapter with explicit Python3.12 AMD64 and hash-pinned pywinpty3.0.5. Supply `--python` for that environment and `--npm-cli` for the actual npm-cli.js file. The automatic platform workflow prepares both with the shared Core privacy bootstrap. macOS and Linux run the same ordinary journeys through the POSIX adapter. See [platform setup and evidence](local-e2e-platforms.md). Source fixture tests run with `node --test scripts/local-e2e.test.mjs`.

Authentication-negative identity is distinct from access denial: local loopback fallback can remain local-root, so the token-identity stage proves only authentication.

The `permission-denial` stage proves real access denial. It runs in every suite except `admin`.
- The Core fixture (service-lasso/service-lasso#2138) starts a second loopback API server on the same roots, with real MCP OAuth in guarded mode. A fixture-owned ES256 issuer and JWKS mint a short-lived, Core-verified token that carries only `service-lasso:read`. Core relaxes nothing.
- The TUI connects through a metadata-only `oauth-bearer` profile and opens a seeded service's lifecycle view. Core reports `permission denied` for every lifecycle action, the TUI renders that, refuses to open a draft and sends no mutation.
- The runner then submits a `service_start` preview with the same identity. Core must answer 403 `permission_denied`, an unauthenticated request must get 401, and `/api/audit` must show a new `mcp.action.denied` event for that actor.
- The seeded service is removed before later journeys run.

`journey-register` (v2 driver) is hermetic. Core's fixture serves an approved-publisher release (`service-lasso/lasso-archive@v0.0.0-operator-e2e`) through the explicit, test-only `operatorReleaseRegistrationLoopbackOriginForTests` option. Production registration stays locked to `api.github.com` and GitHub HTTPS assets. The journey:
1. proves the local and Core refusals;
2. previews and declines with no execute;
3. previews again, types the exact phrase and executes once;
4. checks the `service_registration succeeded/` readback and that the registered service is visible from Core.

No stage in `--suite all` is expected to report BLOCKED. Reconnect is bound to increased actual successful health/services request counts in the Core owner’s request observations, rather than a possibly coalesced redraw.

## Manual diagnostic and release tools

These scripts are not wired into CI. They are manual tools that run from a clean
TUI checkout on the platform they require.

- `scripts/verify-tui-features.py` drives a real TUI through the implemented feature surface with `tmux`, captures screenshots and renders a video. Run `python3 scripts/verify-tui-features.py --binary /absolute/service-lasso-tui --url http://127.0.0.1:PORT --token TOKEN --output DIR [--ffmpeg FFMPEG]`.
- `scripts/run-pinned-release-e2e.mjs` exercises the pinned-release check, cancel and install path against a real Core checkout on Linux. Run `node scripts/run-pinned-release-e2e.mjs --core-dir /absolute/core --expected-core-revision FULL_40_HEX_SHA --output-dir DIR [--python python3] [--go go]`.
- `scripts/verify-release-asset-conpty.mjs` (with `scripts/verify-release-asset-conpty.py` and `scripts/verify-release-asset-receipts.py`) downloads, verifies and probes a published Windows release asset against a real Core runtime on Windows ConPTY. Run `node scripts/verify-release-asset-conpty.mjs --core-root /absolute/core [--core-kind source-built|packaged]`.
- `scripts/verify-real-core-conpty.mjs` (with `scripts/verify-real-core-conpty.py`) builds the current checkout and probes ConPTY rendering against a directly started Core on Windows. Run `node scripts/verify-real-core-conpty.mjs --core-root /absolute/core [--core-sha FULL_40_HEX_SHA]`.
