# SPEC-395 · Ordinary focused Logs pause proof

Active / Development. #395 blocks the observed #384 ordinary Linux proof at
44f77ca4, job160954165601. This path builds Go; #389 Rust changes cannot fix it.

## P1 · Diagnose without weakening
Keep selected-row stability and no new follow requests after pause mandatory.
Separate row changes, newly started reads, late completion of prior reads and
unfinished final geometry. Observe existing relay sequence/status metadata and
actual terminal output; never fabricate a completed frame or infer a new request
from a late response alone. Keep public diagnostics bounded to closed labels,
counts and digests. Credentials, raw responses and log cells stay private.

## P2 · Controlled actual reproduction
Use generated local Core/HTTP fixtures and an actual unchanged Go TUI in a real
PTY at compact/standard geometries. Retain a red old-observation case with precise
request/frame timing. Prove negative controls still reject a genuine selected-row
change or a new read after pause. Fix only the observed cause; update this spec
before any required Go product edit. Preserve auth, privacy, operation counts,
process custody, terminal restoration and existing ordinary assertions.

## P3 · Delivery
Run meaningful focused regressions and the corrected real journey. Keep the
hosted failure and exact source/image/fixture pins. Obtain distinct review,
normal required checks and eligible develop integration, then verify postmerge,
update issue/project and clean owned worktree/evidence disposition. No release,
default-client, native Rust or broader qualification change follows.
