# Active · #349 Ordinary Administration fixture

Extend SPEC-005 E2E003/004 and SPEC-006 PLATFORM001–003.

1. In the full ordinary suite, finish and verify the first private backend
   before starting Administration with its standalone fixture lease and
   separate evidence directory. Keep every mode and its existing deadline.
2. Verify each launch and closure against the selected source, tools and
   privacy proof. Require matching Core artifact identity and independent
   credential removal. Reject leaks from either launch in the public summary.
3. Exercise failed teardown, identity mismatch and normal handover. Verify
   real Linux PTY, Windows ConPTY and macOS through ordinary CI. Preserve the
   separate managed-terminal fixture and standalone suite behavior.

The pinned Core builder requires absent dist. After verified closure,
recompute the entire first build inventory, reject links or changed files,
and retain the verified directory under private evidence before rebuilding.
Never delete or replace an unverified build. Fail closed if retention fails.
