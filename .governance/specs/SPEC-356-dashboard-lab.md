# SPEC-356 Rust Lab Dashboard parity

Active development specification for #356.

- CHART-1: CPU, Memory and Network use the lab's shaded braille area style;
  Requests use gradient columns and zero baseline. Dynamic axes retain small
  changes. Invalid or missing observations remain gaps.
- INTERACT-1: All eight existing sections remain keyboard and mouse reachable;
  range, linked inspection, drilldown, consumer sorting and row opening persist.
  `c` toggles previous-window comparison and `a` cycles a local CPU visual warning
  threshold (45/35/25%). Neither changes Core policy.
- HEAT-1: Wide consumer tables show bounded observed per-service CPU history,
  one shared scale and the lab heat palette. Missing observations remain gaps.
- LIVE-1: Every live value comes from supplied admitted snapshots; never import
  the lab simulation, infer missing service telemetry or synthesize history.
- PROOF-1: Test compact/wide frames, chart shading, all sections and interactions,
  invalid/gapped observations and bounded history; run workspace format/test/build.
