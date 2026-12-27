# TUI #397 — bounded exact Lab observations

Development, supporting SPEC-397 FRAME-1 and PROOF-1. Implementation and local
proof complete; distinct review, push, PR/checks and integrated proof pending.

The former harness returned the previous SIM screen after a quiet interval even
when no post-input bytes arrived. The corrected observer drains queued bytes only
for actual input, requires the Ratatui end-of-draw HideCursor suffix and a quiet
interval, and fails after ten seconds rather than accepting an old screen. It
retains only a six-byte rolling suffix and a completion count. Secondary bodies
compare styles as required by #383; all existing scenarios and cells remain.

## Exact local evidence (2026-12-28)

Base: `ffb69ec0ab938d5b28996ea7bdddc905c9b2bf8d`.

- Product: `_verification/sl76-K5CzaL4F/operators/tui-build/release/service-lasso-tui-rs`,
  SHA-256 `19d6c2c5cc8853934d81cfce0f1cc16903ba5e0d45a974c72ca369b3f108567c`.
- Independent Lab: `lasso-lab-rust/target/release/lasso-lab-rust`, SHA-256
  `8f0780b5edc20774bb50b6d2f7c1a5ee8ecf4c6b715a98b640f6157ff700e666`.
- Harness: SHA-256 `b857ec831d305fb1334b7992ff89a464648b0aa0f521c5ba20482d9db2443f41`.
- `python -m unittest discover -s rust/tests -p test_lab_parity.py -v`: four PASS.
  Real independent PTYs cover delayed and fragmented arrival, unchanged display,
  queued startup output and alive/no-repaint timeout. Exact character, foreground,
  background, bold and underline mutation controls each report divergence.
- `python rust/tests/lab_parity.py <product> <lab>`: PASS, zero differences across
  21 complete primary frames and 44 secondary bodies, all with styles, at 80×24,
  128×39 and 240×54. Repeat with four CPU workers and both workers and matrix
  restricted to CPUs 0/1: same PASS. Driver limits the matrix to 180 seconds and
  terminates/reaps all owned CPU workers in `finally`.
- Durable local logs and contention driver belong to this issue under
  `_verification/tui397/styled-ordinary.log`, `styled-contended.log`, `contended.py`
  in the shared sibling evidence directory. Retain through postmerge review;
  coordinator owns subsequent evidence cleanup. An earlier text-secondary run is
  retained as `superseded-text-secondary-contended.log` and does not establish the
  final styled claim. A historical shared product binary exited at startup and
  was replaced for proof by the exact fresh binary above, without editing either.
- `git diff --check`: PASS. No Rust product source changed or release performed.

These are offline demo presentation observations, not Core/live operations,
installed-package qualification, Windows proof or a release-readiness conclusion.
