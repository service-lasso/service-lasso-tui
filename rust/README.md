# Service Lasso · Rust operator

The opt-in Rust client reads live service, dependency, runtime and log data. Go remains
the shipped TUI. Keep using Go for remote connections, sign-in, service
actions and other workspaces. The Rust binary has no lifecycle controls.

## Run from the rust directory

Use current stable Rust with edition 2024 support. In a Unicode terminal of at
least 80 columns by 24 rows, try the explicit offline fixture first.

```sh
cargo run --locked -- --demo
```

For live data, start Core separately and supply its local admin token through
your existing credential environment. The default variable is
`SERVICE_LASSO_API_TOKEN`. Never put a token on the command line.
The default URL is `http://127.0.0.1:17883`. To select another local
port or credential variable, pass the name of the variable as shown below.

```sh
cargo run --locked
cargo run --locked -- --api http://127.0.0.1:17883 --token-env SERVICE_LASSO_API_TOKEN
```

Only numeric HTTP loopback addresses with explicit ports are accepted.
There is no discovery, profile loading, remote OAuth or token persistence.
Connection errors keep the live source selected. Demo mode uses six static
examples and ignores credentials. Use `--no-mouse` for native text selection.

## Controls

| Key | Action |
| --- | --- |
| Up, Down, j, k, Page Up, Page Down, Home, End | Navigate the focused list or inspector |
| 1, 2, 3 | Stack, Dashboard or Graph |
| d, 4 or l | Open details (d) or logs (4 or l) for the selected service |
| Esc outside Stack | Return to the previous view |
| Dashboard | Left/right toggles uptime and restarts, Tab focuses incidents, Enter opens details |
| Graph | Left/right focuses a relation list, Enter recenters or opens the center, i toggles indirect relationships, w jumps to a warning |
| Details | Tab or left/right switches between overview, dependencies, endpoints, variables, setup and actions |
| Logs | Tab or left/right changes stream, / edits literal search on Core, Enter applies, Esc cancels |
| Log history | n older, p newer, [ and ] scroll the message, t or F5 returns to latest |
| Stack Tab or Enter | Switch between the service list and inspector |
| Stack / | Filter locally, then Enter to accept or Esc to cancel |
| Stack Esc | Return focus or clear the accepted filter |
| F5 or Ctrl+R | Request one refresh, including while paused |
| Space | Pause or resume automatic polling |
| ? or F1 | Open help |
| q or Ctrl+C | Quit outside editors and help, or interrupt from any view |

Click a row or scroll a pane. The client preserves selection by service ID.
Installed, configured, running, health and update states are independent.
Unread and pending counts can be unknown. Capability names describe the
inventory response and do not grant permissions.

## Freshness and limits

The client sends authenticated GET requests under `/api/operator/v2` for
`services`, `services/{id}`, `services/{id}/logs`, `graph` and `stack-runtime`.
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
