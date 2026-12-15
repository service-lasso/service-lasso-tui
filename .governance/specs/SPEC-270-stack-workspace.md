# SPEC-270 Stack workspace and service Overview

Active. Issue #270, Phase 2b of #263. Refines SPEC-152, SPEC-243 and SPEC-268.

- VIEW-1. The shared service header presents the selected admitted service identity, description, process and health, plus version, uptime, PID and restarts only when reported by Core. Every L2 service section uses this header and complete current section rows.
- VIEW-2. Overview presents Status, Endpoints and dependencies, available lifecycle actions with reasons, and up to three recent admitted log rows. Missing observations have explicit unavailable states. Supplementary read receipts bind to the current connection, actor/context and selected service and cannot authorize a mutation.
- VIEW-3. Stack retains its health/attention/operation/uptime tiles, runtime-order service table and inspector. Favorites, state, uptime, checks and latency reflect admitted observations. Under 100 columns the workspace stacks panels. The default collapsed Logs dock preserves all 17 shipped service identities in the 140×40 feedback frame.
- VIEW-4. Stack can display an optional selected-service Logs dock. Tab cycles visible panes and z zooms the focused pane within the current level. Selection, focus and viewport survive resize without crossing levels. A dock read never changes the service Logs cursor or follow owner.
- PROOF-270. Verify normal renderer dimensions and missing/error states, typed receipt isolation, focus/zoom/resize and L1/L2/L3 return selection. Capture standard and compact Stack dock and Overview against an isolated source-built Core and the full inventory feedback baseline. Distinct signed-source review, required native CI/E2E and postmerge tree verification precede closure.
