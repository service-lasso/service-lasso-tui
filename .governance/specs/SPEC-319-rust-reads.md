# SPEC-319 — Rust operator reads

Status: Active  
Issue: #319  
Scope: lasso-core, authenticated operator/v2 reads against Core 929f6f89.

- RREAD-1. All reads use the existing loopback-only authenticated GET transport, no redirects, a 256 KiB response limit, one eight-second deadline per call and closed error categories. Reject malformed envelopes and unsafe display strings. Never surface server error bodies.
- RREAD-2. Service detail must match the requested service and expose only summary, provider, dependencies, endpoints, variable, setup and action metadata. Do not return payloads or variable values.
- RREAD-3. Service logs accept a bounded search, stream and continuation. Return one page of up to 25 scoped rows with snapshot binding, expiry, truncation and next cursor. The caller binds subsequent pages.
- RREAD-4. Stack runtime accepts at most 25 unique service IDs and verifies exact row membership, bounded incident history and nullable counters.
- RREAD-5. Reassemble graph fragments over at most 128 pages, preserving missing nodes. Reject inconsistent snapshots, repeated cursors, gaps, duplicates and dangling edges without exposing a partial graph.

Acceptance requires loopback HTTP tests for successful reads, invalid input and rejected responses, plus the existing inventory suite, formatting and strict Clippy. UI, mutation and release behavior remain outside scope.
