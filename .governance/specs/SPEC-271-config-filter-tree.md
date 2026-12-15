# SPEC-271 Config, filtering and dependency navigation

Active delivery: #271, parent #263, Phase 2d. Depends on SPEC-269 and coordinated
presentation integration with #270 and #272. Development targets develop only.

- CFG-1: Config presents admitted scalar fields grouped by selector, typed values,
  modified markers and the selected field's Core constraints. Defaults are shown
  only when Core supplies them; otherwise explicitly unknown. Existing collection
  editors remain available without projecting content into an external document.
- CFG-2: Enter stages typed edits. Ctrl+S reviews the staged config_patch through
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
