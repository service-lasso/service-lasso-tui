# SPEC-314 · Read-only Rust Stack

Active scope for #314 under #312. This additive library implements the initial
Rust Stack screen alongside Go. It follows the operator theme in SPEC-007.
The existing Go product, release entry points and workflows are unchanged.

## STACK-1 · Observations

Render only caller-admitted service rows. A selected service should show its
ID, display name, description, installation, configuration, running and health
states, update status, unread and pending counts, and declared capability IDs.
Unknown counts remain distinct from zero. Keep running and health independent.
No invented metrics, controls for unsupported actions or Core mutations.

## STACK-2 · Source and freshness

Clearly distinguish fixtures from a read-only Core endpoint. Distinguish the
first load, successful observation, empty response, refresh, retained stale
snapshot and unavailable state. Show pause independently and keep last success
separate from fetch attempts. A failed read clears the inventory unless the
caller allows retention. Never supply raw API errors or credential-bearing
URLs to the renderer. The transport and refresh policy live outside this crate.

## STACK-3 · Interaction

Support keyboard and mouse at 80×24 and larger. Link the compact list and
inspector by service ID through filtering, refresh and reorder. No-match and
removed selections must not display an unrelated detail from the previous
snapshot. Filter text and modal help take precedence over shortcuts. Offer
paging, a scrollable inspector, a resize guard, pause, refresh, help and quit.
Discard obsolete mouse hit regions on resize or snapshot replacement.

## Evidence

Exercise the public input and Ratatui buffer with multi-size, keyboard, mouse,
reordering, filtering, freshness, missing data, help, resize and redaction
cases. Run formatting, strict Clippy, unit tests and build. #312 owns executable
integration, terminal restoration and the separate native and fixture proofs.
