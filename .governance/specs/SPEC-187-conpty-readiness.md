# SPEC-187: Bounded ordinary ConPTY readiness

Issue #187, parent #159. Development-only evidence; no native qualification or
release authority. Preserve the pinned Python/pywinpty identity and actual
owned-exit, original-socket and reader-join cleanup invariants.

- CONPTY-1: startup reads tolerate bounded socket polling timeouts and continue
  within the original expectation deadline; timeout is neither EOF nor success.
- CONPTY-2: inspect normalized visible terminal text for readiness. VT controls
  and physical line wraps must not make an otherwise present marker disappear.
  Successful operator/v2 request observations remain mandatory before keys.
- CONPTY-3: failures report a closed expectation identifier, original exception
  type and byte count, never terminal text, tokens, argv or response payloads.
  Keep existing 20-second startup/10-second Core-read bounds unchanged.
- CONPTY-4: record failing hosted/local evidence separately. Controlled transport
  regressions prove timeout/normalization/diagnostic behavior; real Windows
  evidence requires ten consecutive windows-latest workflow runs without rerun.
  Document local pinned Python, Node, Go, clean source and private-root inputs.
