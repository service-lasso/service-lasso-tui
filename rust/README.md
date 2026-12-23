# Service Lasso · Rust operator

The Rust TUI runs alongside the shipped Go client. It supports local Core
connections, seven workspaces, and guarded start, stop and restart.
Keep using Go for remote OAuth, stored profiles, configuration writes, package
installation, terminal sessions and other workflows outside this port.

## Connect

Use stable Rust with edition 2024 support. From the rust directory, run one
of these commands in a Unicode terminal of at least 80×24. Try 140×40 for the
Graph overview, runtime history, log dock and the full navigation labels.

```sh
cargo run --locked --release
cargo run --locked --release -- --connect
cargo run --locked --release -- --api http://127.0.0.1:17884
cargo run --locked --release -- --demo
```

The endpoint comes from `--api`, then `SERVICE_LASSO_API_URL`, then
`http://127.0.0.1:17883`. Only numeric HTTP loopback origins with explicit
ports are accepted. The client verifies operator discovery and the reconciliation
context before loading inventory. Without a credential, it uses the local
identity permitted by Core. Core can deny that identity.

Use `--token-env NAME` or `SERVICE_LASSO_API_TOKEN_ENV` to require an environment
credential. Otherwise the default variable is `SERVICE_LASSO_API_TOKEN`.
A rejected token never triggers a tokenless retry. Never pass a token as an
argument. F6 opens connection setup. Tab selects the masked credential field,
Ctrl+U clears a field, F7 switches authentication mode and Enter connects.
Editing the target clears typed credentials and prevents forwarding the
original environment credential to a different address. Switching creates a
fresh session. Credentials and receipts are held in memory only.

Demo uses six static examples, ignores connection settings and disables live
actions. A live failure never substitutes demo data. Use `--no-mouse` for native
text selection.

## Controls

| Key | Action |
| --- | --- |
| 1 Stack | Select a service, use o to sort or * to pin. The log dock follows selection. Press V for variable metadata |
| 2 Dashboard | Press t for the time range, o to change the consumer ranking and left/right to inspect history. Press h for service health |
| 3 Graph | Drag to pan or use H J K L. Wheel or +/- zooms. f fits, g toggles focused relationships, i shows impact and w finds warnings |
| 4 Activity | I Inbox, Q Queue, A Audit |
| 5 Catalog | B Browse, I Installed |
| 6 Infrastructure | N Network, R Routes, T Telemetry |
| 7 Administration | S Security, M MCP |
| : or Ctrl+K | Search destinations, then press Enter |
| Tab or Shift+Tab in 4–7 | Change section. Use / to filter, [ and ] to scroll the inspector, Enter to inspect an associated service |
| d or l | Open details or logs for the selected service |
| Esc outside Stack | Return to the previous view |
| Details | Tab or left/right switches between overview, dependencies, endpoints, variables, setup and actions |
| Logs | Tab or left/right changes stream, / edits literal search on Core, Enter applies, Esc cancels |
| Log history | n older, p newer, [ and ] scroll the message, t or F5 returns to latest |
| Stack Tab | Switch between the service list and inspector |
| Stack Enter | Open the selected service details |
| Stack / | Filter locally, then Enter to accept or Esc to cancel |
| Stack Esc | Return focus or clear the accepted filter |
| F5 or Ctrl+R | Request one refresh, including while paused |
| Space or the pause control | Pause or resume automatic polling |
| F2 | Open Administration → Instances |
| F4, comma or F6 | Open live connection setup |
| ? or F1 | Open help |
| q or Ctrl+C | Quit outside editors and help, or interrupt from any view |

Click a row or scroll a pane. Uppercase shortcuts use Shift. The client preserves selection by service ID.
Installed, configured, running, health and update states are independent.
Unread and pending counts can be unknown. Capability names describe the
inventory response and do not grant permissions.

## Service operations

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

## Freshness and limits

The client reads public operator projections under `/api/operator/v2` for
`services`, `services/{id}`, `services/{id}/logs`, `graph` and `stack-runtime`, plus the list routes for workspaces 4–7.
Dashboard batches up to 25 services and shows workspace counters once. A
temporary runtime outage leaves partial coverage visible. Graph arrows run
from dependency to consumer. Missing nodes cannot open a service.
Details display metadata only. No variable values or execution forms are requested.

Log search goes to Core as a query parameter. Avoid entering credentials.
Selecting a log record holds the page. Up to 64 pages of 25 records are kept
in memory for the active query. A changed or expired snapshot requires F5.
Switching stream or applying a new search discards the previous pages.
Automatic refresh reads the latest window, so short-lived records can be missed.

The next
automatic read starts five seconds after the previous one completes. Pause
allows an in-flight read to finish. Requests never overlap. Last success is
the client receipt time in UTC. A timeout or temporary outage can leave stale
rows visible. Access denial, malformed data and incomplete snapshots clear
the inventory. A successful empty response is distinct from an unavailable one.

Requested page size is 25. Core 929f6f89 can ignore pagination and return
the first 100 services without reporting truncation. The client rejects this
ambiguous single-page cap as incomplete. See [Core #2166](https://github.com/service-lasso/service-lasso/issues/2166).
Core does not supply CPU or memory measurements in these projections.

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
