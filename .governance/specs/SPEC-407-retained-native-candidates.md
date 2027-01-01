# SPEC-407: Retained native TUI development candidates

Active / Development. Issue #407 under #376, #382 and #386.

R1. A development-only, contents-read workflow resolves one exact current
`develop` product revision for all six native hosts. Bind clean product source
and native archive output to that revision. Use the separate, exact builder
`1f3c80d5fb8c6d6b25a133fa318b2bb15a3f46a2` and record its tree and script
digest independently; never substitute builder identity for product identity.
Preserve existing candidate, negative-control and applicable PTY contracts.
R2. Retain only one canonical candidate archive and one closed development
receipt per target, including archive and binary digests, exact source and
builder identities, run, attempt and job binding. No catalog admission,
publication, deployment, release or adoption claim.
R3. Independently verify downloaded bytes against the original workflow run,
job and artifact metadata, expected target, exact source/builder identities,
canonical inventory and image, rejecting missing, substituted, duplicate or
mismatched evidence. Test positive and negative cases. The historical missing
artifacts remain recorded; hosted executions and integrated #384/#387 proof are
separate requirements. Distinct review precedes the first hosted trigger.
