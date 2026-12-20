# SPEC-243 Level-scoped keyboard navigation

Active; issue #243. Refines SPEC-001 KRT-002/KRT-009 and SPEC-185.

NAV-1: L1 Stack/Fleet/Activity/Catalog/Admin/Instances uses Left/Right and 1–6 only to switch views. Up/Down selects rows; Enter descends into the selected item.
NAV-2: L2 stays inside that item. Left/Right and section letters change its sections; digits never navigate. Enter descends into a local task. Existing operations remain reachable locally or through the palette.
NAV-3: L3 handles only task input. Escape returns one level preserving section and row; L2 Escape restores its L1 selection.
NAV-4: Global help (?), palette (: / Ctrl+K), quit (q), and interrupt (Ctrl+C) remain available. Palette results expose destination breadcrumbs and are the only cross-level jump.
NAV-5: Breadcrumb always names level, one current-level tab strip, footer advertises only handled keys. Regression proof covers scoped arrows/digits, return selection and footer parity.

## Delivery proof

`internal/app/operator_navigation_test.go` exercises NAV-1..5 through Update:
root arrows in both directions and all six digits; scoped sections and digit
rejection; a continuous L1 → L2 → L3 → L2 → L1 round trip; global dispatch
at every level; literal quoting; bounded sanitized inspection; palette return
frames; retained dispatched catalog/register/restore custody. An HTTP fixture
executes a catalog submission after a palette jump, admits its exact original
operation, and settles readback without replay.

Ordinary Core PTY/ConPTY drivers use scoped transitions and breadcrumbs. Script
unit tests are harness proof, not real-Core proof. Hosted platform gates and
independent exact-candidate review remain required before the parent integration
role considers normal merge into develop.

NAV-6: Preserve configured-profile cycling as an Instances-local L1 Alt+C binding. It starts the new session at L1 Stack, retains durable custody rules, and is neither advertised nor handled at other views/levels. It works without Core instance inventory.

NAV-4 input robustness: only the active typed queue-defer RFC3339 field and the required Core-provided queue-plan confirmation field ignore ConPTY synthetic NUL events before quote-arm consumption. NUL-only events retain the arm; NUL-prefixed printable batches retain their printable data and global/quoted interpretation. Pasted input and all other fields, including explicitly quoted payload C0 data, remain unchanged.

Issue #249 refines NAV-3/NAV-5: Config L3 names the active field or collection editor by its declared selector, and identifies configuration preview separately. The editable Config screen advertises Enter review all changes exactly once in its footer; existing stage/next-field/collection, global keys and Escape behavior remain unchanged.

Issue #254 refines NAV-3/NAV-4 through SPEC-254 INPUT-1..3: focused task
fields own q/?/: and consume Ctrl+K locally; Ctrl+C and task Escape retain
their existing ownership. Unfocused dirty unsent drafts require explicit quit
review. Confirmed writable terminal input remains inside its guarded handler;
read-only mode retains host globals. Existing
queue synthetic-NUL and Ctrl+V quote handling remain additional input paths.

## Issue #258: read-safe navigation

NAV-7: Read-only row movement during a pending initial read is bounded and
scoped to the exact connection/profile, route, filter, selection and request.
The unopened startup Stack intent may bind only to its own successful bootstrap
and first admitted Stack read. Failed or superseded reads discard it.
NAV-8: Stack Enter during refresh retains the selected service identity, resolves
that identity in the replacement admitted page, and never uses an inherited row
index. Startup Down, Down, Enter opens the third admitted service; Escape restores
that row. Enter ends the gesture; subsequent keys cannot replay into L2/L3.
Only row movement and Stack service inspection may defer; tasks, confirmations,
and mutations are never replayed. Route, filter, selection, context or profile
changes retire the intent. Existing scroll/follow/custody behavior remains owned
by its current handlers.


## Issue #259: scoped bindings and refresh

NAV-9: F5/Ctrl+R performs an original-context read at L1/L2, including stale
and failed reads. Legacy r remains unadvertised except the exact Config Backups
guarded restore and retained L3 status actions. Config Backups refresh preserves
its subtab and bounded selected row. Focused tasks, modal and terminal custody
retain their handlers; refresh never executes an operation.
NAV-10: One scoped binding declaration supplies footer labels and dispatch
eligibility for navigation and local Phase 0 keys. Advertise page continuation,
service log follow, editor quote and operation controls only in their owned
scope. Preserve Config's single Enter review hint and Alt+Enter stage gesture.
NAV-11: Complete key/label groups wrap before viewport selection. Ordinary,
Stack, Logs and Service Overview renderers reserve their actual footer height;
selected rows, warnings and previews retain their existing priority. Verify the
actual renderers at 80×24 and 120×36. Instances ambiguity recovery returns to L1
with Esc before Alt+C. Dead dashboard implementation is removed while padLine
remains shared. Hosted and scratch-Core proofs remain distinct.

Issue #259 compatibility with #257: Help and footer use the same permitted
binding decisions, including current read admission for L2 service Reload and
L1 Fleet A/Z. Their availability, preview and exact typed confirmation remain
owned by SPEC-257. A pending or unavailable Reload is an explicit L3 task with
only local Esc; it never borrows retained-operation status or draft controls.
Pause/resume and follow/stop-follow labels describe their current state. Config
Backups continuation requires a current, loaded, non-stale history read; Restore
labels share the original guarded-preview readiness checks without granting
execution authority.

Issue #259 compatibility with #256: L1 peer brackets use the scoped declaration
in dispatch and hints; L2 single-section items show compact item context and do
not bind arrows or fabricate a section key. Named Fleet action selection survives
both ignored arrows. Owner-local retained Reload status reads preserve only the
original Logs/Config return frame; invalidation still retires all pending
availability/preview intent and never replays a mutation.
