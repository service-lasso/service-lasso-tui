# #373 · Rust profiles and authenticated remote sessions

Implements SPEC-373 PROFILE-1, AUTH-1, SESSION-1, PROOF-1. Preserve Go profile
schema and users; no credentials persisted, no implicit issuer flow or revocation.
Parent confirmed shared in-memory credential and local-retirement semantics.
Separate branch from develop; integrate launcher #372 only after its normal merge.
Proof and distinct review pending. No live user migration or publication.

Local Linux source proofs pass: core profile/admission/header/retirement tests,
workspace tests and existing terminal.py. New native profiles.py passes empty-PATH
profile A/B isolation, Instances Alt+C, local logout/no implicit env reuse,
explicit reauthentication, wrong-token retry, TLS generated-root success,
unknown-root and hostname refusal, redirect refusal and private canary exclusion.
The trust file is process-local and temporary; no host trust or live Core writes.
Failed development observations retained: missing HashSet import during parser
refinement; a navigation-label string replacement initially touched its test
expectation and was restored; the original close-row proof then passed unchanged.
Literal Go environment references deliberately expand the old shell-only grammar;
its invalid-reference privacy case now uses an actual invalid OS key, preserving
its assertion. Hosted gates, launcher integration, distinct review and postmerge
proof remain pending.

Normally merged through #378 at b3417c175ef28fb961f21e1c7fe0c9ed8749fb63 after
distinct exact review and required checks. Exact postmerge Linux fmt, workspace
tests, strict Clippy/build, native launch/profiles/original terminal proofs pass.
All three hosted Rust platforms and Go builds passed. Issue #373 closed; owned
worktree/local branch removed. Extra ordinary Go E2Es remain actively monitored;
no additional native-platform UI or issuer revocation claim is inferred. Logs
/tmp/sl-tui373-postmerge-*.log remain owned until coordinator evidence archival.
