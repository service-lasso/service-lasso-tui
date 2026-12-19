# SPEC-312 · Parallel Rust client

Active · #312 · first read-only slice of the operator port

## RST-1 Product boundary

Keep the Go source, default build, packaged @tui, launcher, manifest and release
workflow intact. Add an opt-in Cargo workspace under rust/ and a separate
service-lasso-tui-rs executable. The UI depends on projected values, never
HTTP or stored credentials. The transport and UI dependencies are tracked in
#313 and #314. This milestone does not authorize shipping the Rust executable.

## RST-2 Connection and data

Default to the Go client's local loopback URL and local admin token environment
variable. Accept an explicit numeric loopback HTTP endpoint and credential
environment variable name. Reject invalid configuration before terminal
takeover. Never echo untrusted arguments, credentials or response payloads.
Request only operator/v2 service inventory. Never mutate Core, forward
credentials to a different origin or infer health from process state.
Only explicit --demo selects the labelled in-memory dataset. Live errors must
never select that dataset. Demo must not read a credential or contact Core.

## RST-3 Session

Render before waiting on HTTP. Use a single worker, no concurrent refreshes
or unbounded queues. Support keyboard and optional mouse, filtering, manual
refresh, pause, terminal resize and exit while HTTP is pending. Pause stops
scheduling. An already issued read may complete. Preserve the last success
time on transient failure, clearly label retained rows stale and clear them
on authentication, authorization or invalid/incomplete data. Keep identity
across reordered rows. Restore the ordinary terminal and mouse mode on
exit, returned error or unwind.

## RST-4 Proof

Require formatter, strict lint, locked workspace tests and build. Exercise
the executable in a PTY against controlled local HTTP including an error,
explicit demo and keyboard input. Check the current Go suite and build.
Distinguish test fixtures, real source-built Core, hosted CI and installed
release evidence. No platform or release parity claim.
