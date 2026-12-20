# Issue #271 delivery evidence

Implementation and evidence for [PR #292](https://github.com/service-lasso/service-lasso-tui/pull/292).
Final review/check/merge and postmerge closure receipts live on that PR and issue
#271. This is source-built integration evidence, not release qualification.
SPEC-271 CFG-1..2, EDIT-1, FILTER-1, TREE-1, PROOF-271.

## Independent primitives

Signed/pushed candidate `1ce7236` follows spec checkpoint `ae086bd` and helper
checkpoints `95b9653`, `bf56237`, `a79f920`, `26511b7`.

Go 1.26.11 source tests prove admitted scalar projection, optional explicit
null/unset, old-field draft equivalence, malformed/foreign YAML refusal, typed
constraints, duplicate/missing selectors, no aliases/anchors/multiple documents,
credential environment omission, Windows/POSIX literal editor arguments, actual
POSIX editor process valid/invalid save and private-file cleanup, held-root
identity across directory replacement, fuzzy Unicode positions/order and graph
cycle/missing-node representation. Typed grouped row/constraints/diff helpers
retain collection content outside external projection and display unknown defaults
when Core does not supply them.

`go vet ./...`, `go test ./...`, `go build ./...` passed on `26511b7`.
`go test ./internal/app -run TestConfigEditor -count=1` passed on `1ce7236`.
At that primitive checkpoint, shared reducer/view integration and complete
candidate proofs remained outstanding.

## Real browser prerequisite and comparison limits

Owned evidence root:
`/home/maxbarrass/projects/service-lasso/_verification/tui-271-web-develop.fUO017`.
Exact built current-develop Web source: `d5505ff55b8c99e344c955dba0c648ae12c1e48a`.
Dedicated Core source: `929f6f89ef73cca9625dc9704a37b4bd569a4528`.
Production Broker tag: `2026.10.15-3590178`; downloaded binary SHA256:
`555c23a6f0925e34351e797f414c3a58db67aaa889a4c7462de8b000dcd2bf9a`.
This is source-built integration evidence, not installed release qualification.

Real ordinary browser Bootstrap returned 201/setup_complete and first-run
acknowledgement returned 200. No credentials, credential screenshots or request
bodies are retained. Scratch credentials stayed in memory.

### Packaged production hosting

The actual browser failed the CDN Monaco loader request with reason `csp`;
Config's surrounding card/Save control appeared but zero editor instances or
textareas mounted after 45 seconds. Production runtime CSP remains unchanged.
Retained `web-packaged-config-summary.json` and
`web-config-readiness-first-failed.json`. Owning defect:
[Web #776](https://github.com/service-lasso/lasso-serviceadmin/issues/776).

### Stock supported Vite preview

The same unmodified built source, stock preview entrypoint and real configured
`/api` proxy loaded Monaco with no resource errors. Stub log middleware was not
enabled. Ordinary browser native editor focus, nonsecret config clipboard paste,
audit reason and Save returned PUT200. Direct actual Core
`/api/services/operator-logs/config` readback persisted the same safe `serviceorder`
field 3→7. Retained `web-preview-config-readiness-summary.json` and its actual
helper. This is editor readiness proof, not a timed task comparison.

The real full journey is blocked at Start. Ordinary browser Token login returned
200; the subsequent actual credential-bearing security request identified
`local-token` with permissions `["*"]`, matching the direct TUI-token actor.
Both real visible Start controls are disabled with the non-authoritative
permission reason. Core dashboard granted start with requiresConfirmation:true;
Web's exact policy expects false and fails closed. Core v2 lifecycle availability
reports service_start supported/available true. No forced click, API mutation
substitute, confirmation weakening or complete Web duration is claimed.
Owning defect: [Web #777](https://github.com/service-lasso/lasso-serviceadmin/issues/777).
Retained `web-unpaired-journey-summary.json` explicitly records completed:false,
blocked state and gestures through the blocker. Reusable `timed-web-journey.mjs`
exists for eventual ordinary operation, with click/chord/text/event accounting.

All completed browser receipts record closed Core/Admin ports and removed private
scratch. One early preview-helper unhandled promise timeout exited before its
finally block: owned Broker child was explicitly stopped by exact scratch cwd,
registered Core port37297 was verified closed, no remaining owned children were
found and `/tmp/sl-271-web.BX1g0n` was removed. The failure and cleanup are retained
in `web-preview-readiness-first-failed.json`; the helper now handles pending
response rejection immediately. Other failed edit-helper attempts are retained
as separate receipts. No unavailable Web task duration is replaced with a stub.

## Actual composed product proof

Signed product candidate `b4ce2ef101b9a2fac9ed37e60e21547828a54d5a` incorporates
actual #270 develop squash `6af1b4e4b3b029dfda4042a6f4907e9b46f5641f` and
#272 squash `bbb033c73d44b3762d251ee2989ba28d97cb4f2d`. Independent exact-source
review, full Go tests/vet/build and 38 Node harness tests passed. The final
evidence-only successor preserves these product bytes; provider receipts bind
its exact final head and required hosted run IDs before normal merge.

Actual Broker-backed TUI keyboard timing completed Start → restored Logs → typed
Config `serviceorder`3→7 → Restart in **9.677s**. It recorded 17 key/chord events
and 176 typed characters (**193 declared gestures**), including both actual `x`
receipt clears. Browser authentication/bootstrap and service selection were
outside the clock. Direct actual Core persisted config, operator-form value and
running-state readbacks agreed. [Timing receipt](271-native/b4-journey-receipt.json).
The exact unmodified Web preview in that same setup used the same `local-token`
actor and permissions but remained blocked at Start by #777. Its independent real
Monaco Save3→7 proof stands; **no complete paired Web duration is claimed**.

Actual `E`/ExecProcess exercised invalid YAML, valid preview, decline, wrong
phrase, valid retry, exactly one execute and durable operation/config readback.
The read-only real Core server witness observed two config-preview200 requests
and one execute200. Invalid YAML, decline and wrong phrase caused zero execute;
valid retry cleared only its retired local phrase error. Persisted/operator value7
and backup+1 agreed. All three editor processes inherited no credential
variables, used0600 files/0700 directories and removed every temporary directory.
[Editor receipt](271-native/b4-editor-receipt.json). Both runtime receipts verify
closed Core/Admin ports, stopped private tmux/owned children and removed scratch.

Eight actual native ANSI frames were rendered and visually inspected at80×24 and
120×36. The disposable service truthfully has no dependency edges; real ordinary
parity E2E separately requires an exact admitted Core edge and the rendered tree
direction. Cycle/shared/missing-node and navigation behavior also have reducer
and helper proofs. [Capture hashes](271-native/manifest.json).

| Frame | 80×24 | 120×36 |
| --- | --- | --- |
| Modified Config/constraints | [PNG](271-native/modified-config-80x24.png) | [PNG](271-native/modified-config-120x36.png) |
| Config diff/confirmation | [PNG](271-native/preview-80x24.png) | [PNG](271-native/preview-120x36.png) |
| Dependencies | [PNG](271-native/dependencies-80x24.png) | [PNG](271-native/dependencies-120x36.png) |
| Stack Graph | [PNG](271-native/stack-graph-80x24.png) | [PNG](271-native/stack-graph-120x36.png) |

Source regressions reproduce and fix denied retained Config candidates, blocked
editor return, focused-filter parent tabs, hidden operation receipts, adjacent
fuzzy occurrences, all selected fuzzy fragments, relative editor executable
resolution, and generated palette ANSI escaping. Retained log styling and exact
Esc-selected-row restoration remain tested. A 10k-row frame benchmark on the
approved product path measured normal0.654ms, wrapped1.094ms and maximum
single-character search2.761ms; these are source-render timings.

Retained failures include earlier hosted palette/flat-Graph expectations, the
initial linked-worktree build without VCS metadata, and the strict backend
requirement for absent `dist`. No gate was bypassed: a clean single-branch TUI
clone supplies stamped provenance, and the solely owned transferred Core `dist`
was moved aside for the normal source build using its locked dependencies.
Final all-suite/hosted outcomes and normal merge/postmerge/clean disposition are
recorded on PR#292 and issue#271, without another proof-only source commit.

## Subsequent private composition checkpoint

Actual #270 PR #290 landed as develop
`6af1b4e4b3b029dfda4042a6f4907e9b46f5641f`; owned #271 incorporated it in signed
merge `e5436d5`, preserving its hardened E2E harness. Shared #271 integration is
was at that checkpoint still sequenced behind the actual #272 squash.

A private source composition combined reviewed #270 product `0a6cc2d7`, the #272
worker's staged header/log overlay and helper head `48880a8`. It is not an actual
integration candidate. Its patch and baseline manifest are retained at
`/home/maxbarrass/projects/service-lasso/_verification/tui-271-private-integration.patch`
and `tui-271-compose.iu1l5zyz/private-composition-receipt.json`.

Preserved private patch SHA256
`688e842d8b98a89271181390b976f04f1a8d3ba3031f61c911d4b69d16904b37`, built binary
SHA256 `3d8857b5ac85bece663c3e171833686882f4c8b328c1ad8c9df342cd3efc4884`, completed
a genuine scratch Core/Broker TUI journey via a private tmux server in 10.935s:
17 key/chord events plus 176 typed characters (193 declared key gestures). This
includes actual `x` receipt clears and direct persisted/operator/running
readbacks for the same `operator-logs` service and `serviceorder`3→7. Auth,
bootstrap and service selection were outside the clock. The same measured
setup's real browser token actor was blocked at Start (#777), so no complete
paired Web duration exists. This is instrumentation rehearsal, not final timing.

The preserved private binary also passed actual `E`/ExecProcess proof with a
read-only listener on the real Core HTTP server. Invalid YAML caused zero
preview/execute requests. Two valid reviews returned config-preview200; declined
review and wrong phrase caused zero execute; exact phrase caused exactly one
execute200, succeeded own-operation readback, persisted/operator field7 and
backup+1. Three editor invocations inherited no credential variables, observed
0600 projection/0700 directory and left no temporary directory. The actual old
binary result exposed a stale local wrong-phrase message beside durable success;
that failed UI observation and regression are retained for the scoped fix.

Private source tests additionally cover exact level/row Esc restoration,
canonical filter identity, staged collection preservation, unknown/expired/other
actor graph state, cycle/shared references, guarded quit, single execute/readback
and matching-plan retry status. Full source tests/vet/build and sub-1.1ms 10k-row
render measurements passed at recorded private checkpoints. Later private source
refinements have their own source proofs and do not revise the older timed
binary's provenance. No private time, frame or source test substitutes for the
final actual composed candidate.

Both real private rehearsals stopped their private tmux server, closed Core/Admin
ports, found no surviving owned child services and removed scratch data. Exact
receipts: `private-dry-tui-journey-summary.json` and
`private-dry-tui-editor-summary.json` under the owned browser evidence root.
