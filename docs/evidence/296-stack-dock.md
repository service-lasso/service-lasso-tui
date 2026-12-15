# #296 Stack recent Logs dock

SPEC-270 DOCK-296 restores newest admitted rows within the bordered dock and
wide five-row capacity, retaining the three-row dock where the body needs room.

## Candidate observations

- Signed source `172060e27771b5a5d78126a1b2fb605fcccffb9e`: full Go tests,
  build, 80×24 / 100×18 / 100×24 / 120×36 / 140×40 regression and workspace
  goldens pass. `435bd08` restores the unrelated Overview matrix only.
- Unchanged Feedback #30 capture suite passes at exact candidate in a private
  clone whose local `origin/develop` points to the candidate; actual product
  integration refs are unchanged. Synthetic fixture observations are renderer
  proof, distinct from native Core evidence.
- Native source-built Core `929f6f89ef73cca9625dc9704a37b4bd569a4528`
  capture at `172060e` passes: compact latest-only, wide newest three in
  chronological order, eight tiles, full 17-service default inventory,
  focus/zoom/return and selected service. Eight ANSI/PNG captures and bounded
  manifests live at `_verification/tui-296/native-v3` in coordinator custody.
  80×24 and 120×36 PNGs visually inspected. Fixture reaped, tmux closed,
  server and port closed, credential removed, no forced termination.
- Earlier native preflight failures are retained separately: worktree Go binary
  lacked VCS metadata; then source fixture refused inherited `dist`. Neither
  started Core. Clean exact clone supplies VCS-bound binary; inherited build
  preserved at `_verification/tui-296/core-dist-inherited-929` before rebuilding.

Hosted current-head gates, cumulative #276 integration review, exact postmerge
capture and cleanup remain required before closure. No release or deployment.
