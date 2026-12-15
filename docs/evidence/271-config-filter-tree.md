# Issue #271 delivery evidence

Status: active implementation; not complete delivery or release qualification.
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
Shared reducer/view integration and complete candidate proofs remain outstanding.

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

## Remaining acceptance

- Compose actual #270/#272 develop integration; wire primitives to scoped UI.
- Exact-candidate review and required CI; native 80x24/120x36 captures.
- Real guarded TUI edit/confirmation/readback and measured complete TUI journey.
- Normal authorized merge, postmerge verification, issue closure and clean owned
  worktree/evidence disposition.
