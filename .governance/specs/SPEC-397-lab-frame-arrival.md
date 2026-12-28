# SPEC-397 — Bound offline Lab frame arrival

Active Development; TUI #397, supporting SPEC-344 PROOF-2 and SPEC-359.

- FRAME-1: Offline parity must observe complete post-input terminal repaints,
  rather than accepting an existing SIM header after a quiet interval. Bound
  every wait and report missing frames as a failure. Preserve the current exact
  styled primary and secondary comparisons without masking cells.
- PROOF-1: Independent PTY fixtures cover delayed input handling, fragmented
  repaint completion, queued initial frames, unchanged-frame input and a process that never repaints.
  Verify the unchanged 21-primary/44-secondary matrix against the real Lab and
  product binaries under ordinary and controlled CPU contention. Negative
  controls must retain exact character, color and style divergences. These offline observations establish no live Core behavior.
