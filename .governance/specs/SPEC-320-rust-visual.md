# SPEC-320 · Observed Dashboard and dependency Graph

Active for #320. Scope is the read-only presentation library. The session in
#318 owns the source, active view, permissions, global controls and freshness.
The operator/v2 reader in #319 owns transport, validation and page assembly.

## VIS-1 · Runtime Dashboard
Use the inventory as the selection domain. Show running and health
independently. Render bounded uptime and restart comparisons, incident
observations and workspace totals supplied once by the caller. Distinguish
unknown, zero, empty and partial coverage. Never infer resource usage, traffic
or ownership from service status. Preserve a selected ID through refresh.

## VIS-2 · Dependency Graph
Use admitted provider-to-consumer edges. Represent kind and state separately,
including blocked, unavailable or missing endpoints. Preserve shared and
cyclic relationships, with direct and transitive traversal across the full
snapshot. Do not present declarations as observed traffic or executable plans.
Allow drill-through only for a present, available service or provider.

## VIS-3 · Interaction and proof
Render within the caller's body rectangle at 80×21 and above. Keyboard and
pointer navigation, paging and drill-through must survive resize and refresh.
Reject obsolete pointer hits. Verify both views in Ratatui buffers at minimum
and larger sizes, including partial, missing, cyclic and many-node data.
Run locked formatting, strict lint, tests and builds. These are presentation
proofs. #318 supplies executable and live integration evidence.
