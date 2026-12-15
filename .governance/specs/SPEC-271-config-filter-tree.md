# SPEC-271 Config, filtering and dependency navigation

Active delivery: #271, parent #263, Phase 2d. Depends on SPEC-269 and coordinated
presentation integration with #270 and #272. Development targets develop only.

- CFG-1: Config presents admitted scalar fields grouped by selector, typed values,
  modified markers and the selected field's Core constraints. Defaults are shown
  only when Core supplies them; otherwise explicitly unknown. Existing collection
  editors remain available without projecting content into an external document.
- CFG-2: Enter reviews typed edits; Alt+Enter stages and returns. Ctrl+S reviews
  the staged config_patch through
  Core preview, readable diff, exact typed phrase, single execute and durable
  readback. Esc never executes. Preserve revision/model-epoch binding.
- EDIT-1: E launches an editor through tea.ExecProcess on a private temporary YAML
  projection containing only admitted editable scalar selectors. No manifests,
  collection contents, tokens or credential environment. Reject invalid YAML,
  duplicate/unknown/missing selectors, type/constraint failures and oversized
  input locally; reconstruct the same operations as field editing. Remove the
  private temporary directory on all completion/failure paths. Never edit service
  files; the only application write is the existing Core config_patch contract.
- FILTER-1: Scoped fuzzy list filter reports matching/total rows, highlights
  matches and retains original selection when cleared. Focus consumes text;
  Esc clears/exits exactly the local filter before normal level navigation.
- TREE-1: Dependency views use admitted graph edges, state glyphs and start order,
  mark cycles and unresolved nodes, and Enter opens the selected real service.
  Stack Graph is an L1 peer; service dependencies stay L2.
- PROOF-271: Prove draft equivalence, malformed editor refusal and no execute,
  phrase/single execute/readback, fuzzy matching/count/selection, graph cycles and
  navigation. Record 80x24/120x36 native captures and paired real-Core/Web timing
  on the same service/field, exact candidate and environment. Required CI remains
  fully enabled. Source proof is separate from runtime and release qualification.

## Composed behavior refinements

- L3 Config `Enter` remains the existing review-all-changes owner. `Ctrl+S`
  aliases that review; the distinct `Alt+Enter` stages and returns to L2 with
  the same selected field. L2 `Ctrl+S` reviews retained staged operations.
- External YAML includes admitted optional unset scalars as explicit `null`;
  missing keys and required null are refused. Scalar round-trips retain staged
  unprojected collection operations. The process receives no runtime credential
  environment; its held private directory/file identity survives editor saves.
- A focused L3 fuzzy filter consumes text and Esc clears it while returning to
  the original list and selected canonical row. Enter accepts at the original
  L1/L2 level. Accepted L2 Esc must return to L1 in the same gesture; it may
  clear the filter while navigating. At L1, Esc can clear in place. Reopening
  with `/` then Esc provides an in-place L2 clear through a real L3 task.
- Filter candidates and rendering use one admitted row sequence; denied/failed
  forms cannot reintroduce retained selectors or accept editor results. Focused
  L3 hides parent navigation strips and preserves current operation ID/status.
- Logs retain their L2 Core source-search owner; focused L3 viewer search adds
  local fuzzy character highlights/counts without replacing source custody.
  Adjacent occurrences retain separate navigation/highlight boundaries; every
  selected fuzzy fragment keeps focus styling, including retained rows.
- Palette labels escape payload text and wrap before application styling; Graph
  labels and Enter navigation share the L1 Stack peer depth. The real graph
  journey witnesses exact Core edge IDs and their rendered tree direction.
- Graph order is derived from admitted edges, with unexpired same-actor Core
  Overview order breaking ties when available. Running/stopped glyphs require
  that admitted observation; otherwise state is explicitly unknown. Missing
  nodes never navigate as present services.
- Service section navigation clears a prior named shortcut's presentation
  label/ID, preserving the Stack parent and exact settled operation custody.
  Only the actual scoped `x` clears the settled local receipt.
- Valid retry retires only the local wrong-phrase error for that same owned
  confirmation plan. Current server failures, warnings and unrelated receipts
  remain scoped and retained.

Actual #270 dependency landed as develop `6af1b4e4b3b029dfda4042a6f4907e9b46f5641f`.
Actual #272 dependency landed as develop `bbb033c73d44b3762d251ee2989ba28d97cb4f2d`.
The composed renderer keeps both numeric range bounds visible at80x24 and omits
the inactive Config tree header from actionable L3 diff/confirmation frames.
Private composition and real scratch rehearsals remain readiness evidence only;
final proofs bind to the actual composed candidate.
