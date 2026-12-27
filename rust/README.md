# Service Lasso · Rust operator

The Rust TUI runs alongside the shipped Go client. It supports local Core
connections, seven workspaces, guarded start/stop/restart, Catalog install, exact-release registration and service update check/download/install.
Stored profiles and explicit OAuth bearer sessions work natively. Guarded mutation flows are staged under #374 as described below. Local managed terminal sessions open natively when Core grants them. Unfinished workflows remain explicitly unavailable.

## Connect

Use stable Rust with edition 2024 support. From the rust directory, run one
of these commands in a Unicode terminal of at least 80×24. Try 140×40 for the
Graph overview, runtime history, log dock and the full navigation labels.

```sh
cargo run --locked --release
cargo run --locked --release -- --connect
cargo run --locked --release -- --api http://127.0.0.1:17884
cargo run --locked --release -- --api http://127.0.0.1:17884 --view dashboard
cargo run --locked --release -- --demo --view dashboard
```

The endpoint comes from `--api`, then `SERVICE_LASSO_API_URL`, then
`http://127.0.0.1:17883`. Direct anonymous local access uses numeric HTTP loopback origins with explicit
ports. Metadata-only profiles also support local-admin credentials on loopback
and explicit OAuth bearer authentication over verified HTTPS for remote origins. The client verifies operator discovery and the reconciliation
context before loading inventory. Without a credential, it uses the local
identity permitted by Core. Core can deny that identity.

Use `--token-env NAME` or `SERVICE_LASSO_API_TOKEN_ENV` to require an environment
credential. Otherwise the default variable is `SERVICE_LASSO_API_TOKEN`.
A rejected token never triggers a tokenless retry. Never pass a token as an
argument. F6 opens connection setup. Tab selects the masked credential field,
Ctrl+U clears a field, F7 switches local/token access and F4 explicitly selects OAuth bearer mode and Enter connects.
Editing the target clears typed credentials and prevents forwarding the
original environment credential to a different address. Switching creates a
fresh session. Credentials and receipts are held in memory only.

Demo uses the standalone Rust Lab’s twelve simulated services and two-second
telemetry. It disables live actions. Use `--still` to stop the motion effects or
`--focus` to start Dashboard or Graph full screen. A live failure never substitutes demo data. Use `--no-mouse` for native
text selection.

## Controls

| Key | Action |
| --- | --- |
| 1 Stack | Select a service, use o to sort or * to pin. The log dock follows selection. Use G for group cards and V for variable metadata |
| 2 Dashboard | Press t for the time range, o to change the consumer ranking and left/right to inspect history. Use c for comparison, a for the alert threshold and h for health. Click a plot to zoom |
| 3 Graph | Drag to pan or use H J K L. Wheel or +/- zooms. f fits, g toggles focused relationships, i shows impact and w finds warnings |
| 4 Activity | L Live logs, E Events, O Operations, I Inbox, Q Queue, H History, A Audit |
| 5 Catalog | B Browse, I Installed, U Available updates, R Register, S Sources. Browse: a previews install. Register: a opens repository, tag, exact commit and manifest SHA256 fields (Tab changes fields; Enter reviews). Updates: c checks, w downloads, a requests install when Core grants it |
| 6 Infrastructure | N Network, R Routes, P Ports, S Storage, C Certificates, T Telemetry |
| 7 Administration | R Runtime, I Instances, S Security, A Access control, B Secrets Broker, M MCP, U Automatic startup, D Diagnostics |
| : or Ctrl+K | Search destinations, then press Enter |
| Tab or Shift+Tab in 4–7 | Change section. Use / to filter, [ and ] to scroll the inspector, Enter to inspect an associated service |
| d or l | Open details or logs for the selected service |
| Esc outside Stack | Return to the previous view |
| Details | Tab or left/right switches between overview, dependencies, endpoints, variables, setup and actions |
| Logs | Tab or left/right changes stream, / edits literal search on Core, Enter applies, Esc cancels |
| Log history | n older, p newer, [ and ] scroll the message, t or F5 returns to latest |
| Stack Tab | Cycle Services, Favourites, Service groups, Bulk operations and Variables |
| Stack Enter | Open the selected service details |
| Stack / | Filter locally, then Enter to accept or Esc to cancel |
| Stack Esc | Return focus or clear the accepted filter |
| Ctrl+R | Request one refresh, including while paused. F5 refreshes live data |
| Space or the pause control | Pause or resume automatic polling |
| F2 | Open Administration → Instances |
| F4 | Open Diagnostics |
| Comma | Toggle chart guides, pause, choose a 2, 1 or 5 second poll interval, switch to Instances, change motion or reset display settings |
| F6 | Open connection setup. Tab changes fields, F2 chooses the next configured profile, F4 selects OAuth, F7 switches local/token, Enter connects |
| F10 | Retire the local session and enter fresh credentials. Pending or uncertain operations keep their original custody |
| Alt+C in Administration → Instances | Switch to the next configured profile using its own credential. Starts at Stack |
| z or m on Dashboard and Graph | Toggle focus or motion |
| ? or F1 | Open help |
| q or Ctrl+C | Quit outside editors and help, or interrupt from any view |

Click a row or scroll a pane. Uppercase shortcuts use Shift. The client preserves selection by service ID.
Installed, configured, running, health and update states are independent.
Unread and pending counts can be unknown. Capability names describe the
inventory response and do not grant permissions.

Live service groups filter the latest Core running and health states. Demo
uses the Lab’s named groups. Select a card and press Enter to see its members.
Escape clears the active group.

The live Stack log dock starts on the selected service. Click All logs to merge
the most recent log pages for up to 25 admitted services, or Events to inspect
recent incidents. An incomplete aggregate is reported as unavailable.

## Service operations

Mark rows with **m**, then press **b** to review them together. Press **s**,
**x** or **r** to request a preview for the first marked service. Each target
requires a separate Core preview and phrase. After a successful receipt, Enter
requests the next preview. Escape discards the remaining queue. No target is
automatically submitted.


From Stack or Details choose **s** to start, **x** to stop or **r** to restart.
Review Core’s preview and all affected services. Use Page Down for long plans.
Type or paste the exact phrase and press Enter. Esc cancels before submission.
The client checks the current identity, action grant, revisions and expiry
before sending a single execute request.

F3 opens the latest operation. A queued receipt is provisional. Only Core’s
terminal status establishes the result. F5 retries a status read while pending.
An unknown submission outcome blocks further actions and connection changes.
Check Core before retrying. Ctrl+C ends local tracking and does not cancel a
service action. There is no cross-process receipt recovery in this client.

## Managed terminal

Open a current service's Details, press **P** for Operations, then **t** for
Terminal and **Enter** to attach. Core must offer a running managed terminal
through the local loopback connection. An unavailable service or denied identity
stays unavailable; demo does not open a connection.

Attachments start read-only. **F2** requests input and process-resize approval;
review the prompt and press **Enter** to enable it. **F2** disables input again.
**Esc** or **Ctrl+]** detaches while the service continues running. **Ctrl+C**
closes the local TUI. While input is enabled, ordinary typing and supported paste
reach the process, including **q**. A smaller-than-80×24 host disables input and
requires a fresh confirmation after enlargement.

Core output gaps are shown explicitly. Final output remains visible after the
process exits. A changed launch or denied session clears the attachment; reopen
it explicitly to attach again. Terminal bytes, credentials and input approvals
are transient and are not saved in profiles or operation receipts. Host control
sequences and clipboard requests from process output are discarded.

The recorded production keyboard proof covers generated Linux native sessions
at 80×24 and 120×36, including input, resize, reattach, gap/final output, Observer
refusal, launch changes, terminal restoration and captured-process drain. A separate Linux x64 normal catalog Echo run covers rendered cells, explicit
resize approval, detach and same-session continuation. Its calling controller
holds the native process image and verifies SQLite preservation after restart.
Independent catalog input effects, other native hosts, SSH #280 and
expiry-crossing UI qualification remain separate gates.

## Freshness and limits

The client reads public operator projections under `/api/operator/v2` for
`services`, `services/{id}`, `services/{id}/logs`, `graph` and `stack-runtime`, plus the list routes for workspaces 4–7.
Dashboard batches up to 25 services and shows workspace counters once. A
temporary runtime outage leaves partial coverage visible. Graph arrows run
from dependency to consumer. Missing nodes cannot open a service.
Ordinary Details reads display metadata only. Terminal output starts only after explicit attachment. No variable values or service execution forms are requested.

Log search goes to Core as a query parameter. Avoid entering credentials.
Selecting a log record holds the page. Up to 64 pages of 25 records are kept
in memory for the active query. A changed or expired snapshot requires F5.
Switching stream or applying a new search discards the previous pages.
Automatic refresh reads the latest window, so short-lived records can be missed.

Enter from a fresh Logs page opens the focused viewer. **/** edits a local find
query; **n/N** moves between occurrences, **w** toggles wrapping, **T** toggles
timestamps and **s** cycles streams. **f** follows the newest window, **g** selects
the first retained row and **G** returns to the newest window and follows it.
Focused visible follow reads once per second after the prior read completes.
Esc leaves query editing, then leaves the viewer. An original selected row is
restored only if its exact contents remain in the admitted page. L2 search still
goes to Core; local find does not change it. Stream or Core-search changes retire
the old local query immediately. Wrap and timestamp choices survive stream changes.

The focused viewer retains at most 10,000 rows. Only exact contiguous overlap
joins windows; gaps start a new segment. This does not provide lossless forward
log delivery. **y** emits one OSC52 sequence for the current escaped row after
a fresh draw and admission check. Stale, expired, busy, demo and query-editing
states cannot copy, and TERM=dumb refuses it. Emission does not verify clipboard
contents. Generated Linux keyboard evidence covers 80×24 and 120×36 against its
pinned Core fixture; other hosts, SSH and current combined Core privacy remain
separate qualification work.

By default the next
automatic read starts two seconds after the previous one completes. Pause
allows an in-flight read to finish. Requests never overlap. Last success is
the client receipt time in UTC. A timeout or temporary outage can leave stale
rows visible. Access denial, malformed data and incomplete snapshots clear
the inventory. A successful empty response is distinct from an unavailable one.

Requested page size is 25. Core 929f6f89 can ignore pagination and return
the first 100 services without reporting truncation. The client rejects this
ambiguous single-page cap as incomplete. See [Core #2166](https://github.com/service-lasso/service-lasso/issues/2166).
The optional `resource-samples` route supplies Core host counters and per-service
root process measurements. The client computes rates across matching lifetimes.
Process CPU measures one logical core at 100%. Memory is resident memory of the
supervised root process and excludes descendants. Requests measure Core API
traffic. Disk rows are individual device rates and should not be summed across
partitions. A new session needs time to fill its history. Gaps, missing counters
and unsupported platforms do not use the terminal machine’s measurements.

Core permissions and route availability determine what appears in each view.
When the release catalog route is unsupported, Browse identifies registrations
from Core’s service inventory. A registration alone gives no installation
authority or evidence of an available release.

## Development

`lasso-core` admits Core responses, `lasso-ui` renders projected rows and
handles input, and `service-lasso-tui-rs` owns terminal modes, the reader,
refresh scheduling and demo selection. None is published as a library.
The executable name avoids collisions with the Go client.

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace
# Linux, using Cargo's default target directory
python3 tests/terminal.py target/debug/service-lasso-tui-rs
```

The PTY test uses a private loopback fixture and checks interactive refresh,
temporary failure, denied access, recovery, exit during a pending read and
terminal restoration. Use your own target directory if Cargo overrides it.
Hosted checks cover the workspace on Linux, Windows and macOS. They do not
package the Rust client or establish release parity.

### Visual verification against the standalone Rust Lab

The Rust tests include frozen reference rows and style checksums for every
primary frame. To repeat the independent comparison on a POSIX host with
Python and pyte, run this from the Rust workspace with both binaries built.

```sh
python3 tests/lab_parity.py target/release/service-lasso-tui-rs ../../lasso-lab-rust/target/release/lasso-lab-rust
```

This checks all seven primary frames at 80×24, 128×39 and 240×54, then
compares the text of 44 secondary view bodies at 128×39. Motion is frozen.
Use a live Core for authorization, process measurements and lifecycle tests.

Catalog mutations first recheck Core admission and public release identity, then show the bound preview. Review all effects and type the exact Core phrase; update check requires an explicit Enter with no phrase because Core marks it nonconfirming. Esc cancels a draft. An accepted operation is tracked until its durable receipt is read back. Catalog install additionally verifies the exact package, service and installed version; registration verifies the target registration and reports runtime installation separately. A missing optional result triggers source readback. Download receipts explicitly report that artifact bytes were not independently verified. A failed or uncertain submission is never retried automatically. F5 retries receipt reads only. Demo never submits a mutation.

For an isolated actual-Core integration proof with disposable catalog/registration data, use a built Core checkout: `LASSO_CORE_PROBE_TARGET=/tmp/catalog-core-target node rust/tests/catalog_core.mjs /absolute/path/to/Core`. The proof starts its own loopback Core, replaces remote release metadata with fixtures, checks exact Catalog version and registered target, and removes its temporary workspace and registries.

Core versions that return an unsupported update form cannot install updates through operator/v2; the Rust client reports that refusal and submits nothing. Update check and download use the live lifecycle grants. Update check state comes from the typed update form, and any installed artifact tag comes from installed metadata rather than service-list defaults.

For a granted update installation, candidateId is the exact public release tag. The client preserves it and requires a fresh installed-artifact tag to match after success; a declared manifest version does not satisfy that check. The actual-Core probe exercises installation when supported, and asserts explicit unsupported refusal on older Core.

## Standalone executable

After `cargo build --locked --release`, run `target/release/service-lasso-tui-rs`
directly (add `.exe` on Windows). It needs neither Go nor Cargo on PATH. An
optional leading `--rust` preserves explicit local launch invocations; `--go`
and unsupported options fail without starting a different client.
`--help` and `--version` work without a terminal, Core or connection settings.
Use either informational option alone, optionally preceded by `--rust`.

Plain builds report `dev unknown`, independently of the internal Cargo package
version. A controlled build can set both `SERVICE_LASSO_TUI_BUILD_VERSION` and
`SERVICE_LASSO_TUI_BUILD_REVISION` (full lowercase 40-character Git SHA) to embed
its exact product identity. Both are required together; invalid values fail the
build. Date-based release tags must end in the matching seven-character revision. Build owners must bind these values to the actual source candidate.
This entrypoint change does not alter the paired Go/Rust release archives or
authorize a release. Linux direct executable proof:
`python3 tests/launch.py /absolute/path/to/service-lasso-tui-rs`.

## Shared profiles, TLS and session retirement

Use the same metadata-only profile file as Go:

```json
{"defaultProfile":"local","profiles":{
  "local":{"url":"http://127.0.0.1:17883","tokenEnv":"LOCAL_TOKEN"},
  "remote":{"url":"https://core.example","tokenEnv":"REMOTE_BEARER",
    "authMode":"oauth-bearer","scopes":["service-lasso:read"]}
}}
```

Run `service-lasso-tui-rs --connections connections.json --profile remote`.
Flags take precedence over `SERVICE_LASSO_CONNECTIONS_CONFIG`,
`SERVICE_LASSO_API_PROFILE`, `SERVICE_LASSO_API_URL` and
`SERVICE_LASSO_API_TOKEN_ENV`, then selected profile metadata and local defaults.
The file is read only; existing extension metadata and permissions are preserved.
Profiles contain credential variable names, never credential values.

For a manual target, start `--connect`, use F4 to explicitly select OAuth and
paste the bearer credential into the masked Credential field. Remote origins
require HTTPS and the declared read scope; Core independently decides permissions.
TLS chain/hostname validation uses native trust roots. Redirects and process-wide
HTTP proxies cannot forward the credential. There is no insecure TLS option.
Changing a target or authentication mode clears typed credentials and requires
fresh authentication rather than forwarding another profile's credential.

F10 closes the local reader, retires its requests and clears session/draft state
when no pending or uncertain mutation holds custody. Setup then requires an
explicit fresh credential. This is local logout, not issuer token revocation;
OAuth authorization/refresh remains with the operator's credential provider.
No token is saved to a profile, workspace, log or receipt. Core operations already
admitted before a local retirement remain governed by Core's durable receipts.

Linux native proof: `python3 tests/profiles.py /absolute/path/to/service-lasso-tui-rs`.
It uses empty PATH, isolated HTTP/TLS fixtures and generated process-local trust;
it does not alter host trust or an active user's runtime.

## Staged #374 service mutations

F8 opens the selected service Actions menu on Stack or Details; the existing
Stack context menu also includes Configure and Reload. `c`/`R` select these
inside that menu only. Existing detail-tab/navigation keys stay unchanged. Both
use Core's fresh lifecycle availability, immutable preview, exact typed phrase,
one execute and durable operation readback. Configure additionally requires
fresh configured=yes inventory; reload reports fresh observed state without
claiming an independent command effect. Denied or malformed sources do not
dispatch. Linux fixture proof: `python3 tests/service_mutations.py /absolute/bin`
uses an empty PATH at 80×24 and 120×36. This is fixture qualification; actual Core
and hosted native evidence remain separate. Remaining #374 form/history/fleet/
review controllers are not delivered merely because typed sources exist.

Actual Core integration requires explicit normally landed binaries and a matching
parent `revision` file: `python3 tests/service_mutations_core.py /absolute/tui
/absolute/core/debug <exact-core-sha>`. On Core b7f4070d, configure materialized
the owned fixture file and fresh readback passed; reload is explicitly refused
(source_unavailable) before preview/execute. The test creates/drains/removes only
its disposable workspace. This is not live user data or reload qualification.

The staged #374 F8 menu also exposes Configuration fields for admitted public
scalar values. `/` filters, Enter edits a typed JSON value, `u` stages an admitted
unset, `d` discards the selected change and `p` requests the immutable preview.
The review lists staged values before exact confirmation. Source readonly fields
and Core policy denials submit no execution. Catalog mutations and external
editing are not available from this view. `tests/config_patch_core.py` is an
explicit private-fixture keyboard proof, with actual Core #2411 candidate
evidence at both terminal sizes; it does not acquire or launch Core implicitly.

F8 also exposes declared actions (`a`), setup steps (`t`) and retain-data removal
(`D`). In each form, arrows select and `p` reviews the source-bound plan. Action
Enter edits inline JSON when Core publishes a schema; `r` selects the next
admitted reference label or none, and `x` clears private input. Setup `f` and `m`
toggle force/include-manual explicitly. Removal retains config, userdata, backups,
logs and private recovery. All effects require the displayed exact phrase and
full review; changing or closing an unsent selection clears private drafts.
`tests/selected_core.py` and `tests/removal_core.py` are manual explicit-fixture
native keyboard consumers; actual candidate proof covers both terminal sizes.

F8 `h` opens configuration history. Enter reads the selected redacted diff,
Page Up/Down reviews it, `v` reads drift, `n` loads the next bound page, `r`
reloads history and `p` reviews restore. Source/hash drift requires a reload;
restore consumes the exact displayed backup selection and verifies the resulting
configuration hash after the durable operation. `tests/history_core.py` is an
explicit-fixture native proof; previous-reader checks use history/native editor
writes separately from scalar-ledger support.

Graph `M` opens Core preferences. `f` stages favorite, `l` stages integer x,y
layout (or null), `c` clears layout, `x` discards and `p` reviews. Enter explicitly
applies the source-bound CAS review; Core requires no phrase for this family.
Observer credentials remain read-only. These Core values are independent of
Stack `*` session pins and `F` local favourites. `tests/metadata_core.py` proves
that separation against an explicitly supplied native Core fixture.


Activity Inbox and Queue `M` open complete typed review readers in the staged
#374 native client. The ordinary explorer rows grant no writes. Inbox uses `m`
for mark-read, `H` for hide/unhide, and Tab to reload another filter. Queue uses
`K` for acknowledgement, `Y` for an explicit RFC3339 defer timestamp, `P` for a
server-guarded row plan, and Tab to reload another status. Both use arrows to
select, `r` to reload and Esc to return. CAS changes require explicit Enter after
review; guarded Queue plans require Core's exact phrase. Fresh source and actor
checks precede dispatch. Unknown dispatch or interrupted operations retain the
connection lock and never automatically retry an effect. Accepted replies and
independent source postconditions are displayed separately. Actual generated
Core fixtures cover these flows at 80×24 and 120×36; this does not qualify an
installed or released Rust-only product.

On live Stack Actions (`b`), `M` opens runtime fleet review. `A` selects Start
all, `Z` Stop all, `O` Reload runtime and `U` the opposite of Core's persisted
automatic-startup setting. Enter reviews the selected row. Core supplies ordered
targets and the required exact phrase. The existing marked-service batch keys
retain their meaning. Older Core projections show only Start all and Stop all.
Restart-all composition is still outside this checkpoint. Runtime reload has no
published scalar postcondition; accepted operation and independent source checks
are displayed separately.
