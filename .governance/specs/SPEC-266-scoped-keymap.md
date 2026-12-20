# SPEC-266 Scoped binding registry

Status: active · Issue #266 · Parent #263 · Phase 1a

## KEY-1 Scope and dispatch
Use typed L1 view/subtab, L2 item/section, L3 task/text-focus and modal scopes.
A Bubbles key binding registry owns matching, metadata, enablement with reasons,
and execution. Preserve Phase 0 letters, pending navigation replay, profile
cycling, selection restoration, terminal custody and literal task text.

## KEY-2 Presentation
Generate contextual footer, global hints, grouped help and palette key hints
from the registry. Footer includes enabled bindings only. Help includes disabled
bindings with reasons. Resolve conflicts once per scope; no key occurs twice.
Existing footerLines/shellFooterLines/navigationFooter signatures stay stable
for the parallel shell migration; groups are Navigation, Actions, Tools, Global.

## KEY-3 Guarded owners
Existing editors and terminal owner handlers retain preview, exact typed phrase,
single execute and durable readback authority. A binding never grants API
authority; no secrets or first-run browser behavior changes.

## Proof
Per-scope registry parity/uniqueness, reducer owner behavior tests, Go 1.26.11
format/vet/test/build, ordinary three-OS/ConPTY and release-binary CI, isolated
scratch Core screenshots at 80x24 and 120x36. Source evidence and real runtime
evidence remain distinct. No release or deployment is authorized.
