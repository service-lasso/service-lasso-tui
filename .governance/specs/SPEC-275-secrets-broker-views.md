# SPEC-275 Read-only Secrets Broker views

Active; issue #275, parent #263. Extends SPEC-192 BRK-1..2 and SPEC-256.

- **BRK-275-1:** Preserve all six L1 roots and the existing Admin Secrets Broker
  peer/route. L1 Inventory retains its existing stable reference expansion identities. Enter
  opens L2 Inventory, Providers, Topology, Review and RAM files sections; arrows
  and local i/p/t/r/f switch sections without changing levels. Escape restores
  the originating L1 row. Empty admitted inventory still permits inspection.
- **BRK-275-2:** Derive inventory, provider/namespace membership and topology
  only from admitted closed reference metadata. Explicitly label observed
  membership as incomplete until all pages are admitted. Reference state never
  implies provider health or a complete mapping inventory. Keep stable IDs and
  resolve current L2 metadata by ID after refresh, never a captured row string.
- **BRK-275-3:** Provider health/lifecycle/priority/last check, variable mapping
  review and RAM/WebDAV files/grants/downloads are not reported by exact Core
  929f6f89. Render their unavailable state honestly; upstream Core #2162 owns
  these missing projections and guarded provider operations. Core #2163 owns
  legitimate managed source-ID rejection. Never fabricate findings or zeroes.
- **BRK-275-4:** No reveal, secret value/hash/prefix, clipboard or KV write.
  No provider action without separately advertised guarded v2 contracts. Keep
  source unavailable/denied/expired/loading/retained context distinct across
  all sections, using existing actor/connection/page admission.
- **PROOF-275:** Test five sections at 80x24 and 120x36 with synthetic admitted,
  empty, loading, denied, stale/partial and source-unavailable states; stable row
  identity, scope rejection, level keys and no mutation/copy. Run exact clean
  Go test/vet/build and hosted platform/ConPTY/release gates. Capture actual
  native renderer with isolated real Core; synthetic rows do not establish
  genuine HTTP projection acceptance. Distinct exact review before normal PR
  squash to develop and verified postmerge closure.
