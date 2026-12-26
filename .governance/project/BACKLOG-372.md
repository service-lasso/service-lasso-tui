# #372 · Standalone Rust entrypoint

Maps SPEC-372 LAUNCH-1, IDENTITY-1, HELP-1 and PROOF-1. Scope: native command
parsing, build identity, direct-executable/PTY regression and documentation.
Go compatibility and release archive packaging remain unchanged.

Local Linux evidence: workspace tests, fmt, strict Clippy and native build pass.
Direct executable launch.py passes with empty PATH and poisoned connection
settings: native help/version, safe rejection, seven demo workspace selections,
offline setup, credential canary exclusion and terminal mode restoration.
Existing terminal.py passes API fixture/keyboard/mutation boundaries. Its writes
are isolated loopback fixture requests, never active Core writes.
Metadata unit tests and controlled builds reject missing-pair/mismatched suffix
inputs; an explicitly synthetic date/SHA pair round-trips and removing it
rebuilds to dev unknown. This is metadata transport proof, not release provenance.
Initial test compile failure from a stale parser-test unwrap was corrected before
the passing full suite. Hosted checks, distinct review and postmerge pending.
No release, deployment or active Core writes.
