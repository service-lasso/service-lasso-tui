# SPEC-318 · Live read-only Rust views

Active for #318 alongside the Go client. Builds on SPEC-312 and the #319 transport
and #320 visualization dependencies. Preserve the opt-in binary, explicit demo,
local-only credential boundary, responsive terminal and lack of writes.

## LIVE-1 Navigation and ownership

Provide keyboard and pointer navigation for Stack, Dashboard, Graph, service
details and scoped logs. Preserve service identity across navigation and replace
snapshots atomically. Editors and help own input. Resize below 80×24 suspends
navigation. No navigation, pause, resize or retry can apply an old request to
another selection. Keep at most one in-flight read and coalesce the latest intent.
Render loading, successful empty, unavailable, stale, partial and paused separately.
Never retain sensitive rows on permission denial or substitute demo data.

## LIVE-2 Details and logs

Display independent service observations, provider, dependencies, endpoints,
variables and setup/action metadata, with no secret values or execution forms.
Use bounded operator/v2 logs for the selected ID. Offer stream, literal server
search, scrolling, follow refresh, historical pages and return to latest.
Bind continuation to the same query, service, snapshot, revision and expiry.
Reject repeated IDs/cursors. Surface truncation and source errors without
rendering a raw error. Reading history must not silently jump to live output.

## LIVE-3 Visual data

Render observed inventory and stack-runtime, batching at 25 requested IDs.
Keep one workspace observation per refresh. Never add repeated totals.
Distinguish missing measurements from zero and show partial coverage.
Use Core graph fragments, with provider-to-consumer direction, explicit
missing, blocked and cyclic relationships and service drill-in.
Keep demo fixtures visually identified and isolated from live responses.

## LIVE-4 Proof

Run formatting, strict lint, locked workspace tests and debug/optimized builds.
Exercise the binary on a Linux PTY with controlled HTTP and a source-built Core,
including log search and continuation, graph and dashboard, simulated errors and
terminal restoration. Check Go regression tests/build and hosted Rust/Go CI.
Record source, fixture and platform evidence separately. No release or deployment.
