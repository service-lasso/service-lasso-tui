# SPEC-343 · Rust lab Graph and Activity parity

Issue: #343. Status: active. Base: develop. No release authority.

## GRAPH-1 · Truthful topology workspace
Match the sibling Rust lab dark canvas, compact dependency cards, inspector,
requires/consumer lists, viewport overview and fit/zoom/impact controls. Preserve
full-snapshot traversal, cycles, stable selection, keyboard, pointer and resize
behavior. Layout derives from actual nodes and edges. Missing health, CPU, RAM,
ports and versions remain explicitly unreported; availability is not health.

## ACTION-1 · Existing guarded service actions
Restart and Stop route only real, present, available service identities through
the existing availability/preview/confirmation/execute owner. No operation is
executed before confirmation. Stale/error snapshots and demo mode cannot mutate.
No new mutation contract or direct host writes are introduced.

## ACTIVITY-1 · Authoritative timeline
Render admitted Activity records as compact two-line timeline rows with selected
context and related actual records. Shared Browse owns tabs, filtering and data
admission. Unsupported sources remain unavailable; simulated lab content is
limited to explicitly offline visual fixtures. Existing Details/Logs routes keep
selected service identity. New renderer is isolated in activity.rs.

## PROOF-1 · Delivery evidence
Verify wide and compact terminal renders against lab previews, keyboard/pointer
selection and fit/zoom, resize safety, unavailable and stale action refusal,
identity-bound preview and demo refusal. Run Rust formatting, strict Clippy,
workspace tests and terminal integration; obtain distinct exact-head review and
normal required checks before merge. Preserve visual comparisons as evidence.

## LOGS-1 · Scoped Activity live-log table
Activity opens Live logs through the shared Browse owner. A separate pure
live_logs.rs renderer displays one explicitly selected real service's admitted
bounded combined log records, with actual timestamp, stream or reported level,
message, selection and horizontal message context. No fleet fan-out or inferred
severity is allowed. Missing access/running service remains explicit. Distribution
counts describe the visible bounded records only; any timeline uses actual
reported timestamps and cannot imply continuous coverage or a fleet rate. Demo
records remain isolated. Inbox/Queue/Audit retain the separate timeline renderer.
Verify genuine record-field rendering, scope, missing timestamps/levels,
stream-to-severity non-inference, bounded distribution, filtering, resize and
selection/context scrolling.

GRAPH-1 clarification: `/graph` availability does not report running/health.
Available nodes therefore use a neutral marker and explicit availability text;
only actual missing/cycle/blocked facts receive warning styling. Never render a
healthy/running green node from availability alone. Frame the dependency canvas
with its Topology title and keep borders, controls and pointer transforms bounded
at compact sizes. Direct consumer lists remain labeled as direct unless the full
impact traversal is selected.
