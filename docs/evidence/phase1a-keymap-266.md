# Phase 1a keymap (#266)

Development scope: SPEC-266 KEY-1..3; parent #263.
Base: develop e66fe30f2aeb81a65f4db4074d76818db2828d5f.

## Local source proof

Go 1.26.11 Linux; `go vet ./...`, `go test ./...`, and
`go build ./cmd/service-lasso-tui` pass. Existing editor, quote/NUL, pending
navigation, guarded mutation, terminal input custody, profile and footer
regressions remain unchanged. New registry fixtures cover each root journey,
item journey, service section and representative task/modal/input owner;
assert unique keys, matched callbacks, grouped Help membership and enabled
footer coverage. Disabled edit admission and Help scrolling preserve selection.
Palette destination hints only advertise registry-admitted current-scope keys.

## Contract

Registry groups: Navigation, Actions, Tools, Global. The renderer APIs
`navigationFooter`, `footerLines`, `shellFooterLines`, `operatorGlobalHints`
and compatibility `scopedBindings` remain available. Group labels wrap between
complete hints. L1 view/subtab, L2 item/section (including detail/config tabs),
L3 task/text focus and modal scopes retain their own custody.

Owner callbacks retain the existing preview/phrase/execute/readback state
machines. Matching never adds API authority. Printable focused input, quote
processing, pending-navigation replay and managed terminal bytes retain their
preexisting precedence. No letters are remapped.

## Required remaining delivery proof

Distinct exact-head review, all ordinary three-OS/ConPTY and release binary CI
gates, scratch Core terminal captures at 80x24 and 120x36, integration slot,
squash merge, postmerge tests and clean worktree closure remain pending. Local
source proof does not substitute for these gates. No release is authorized.
