# Active · #372 · Standalone Rust entrypoint

LAUNCH-1: The native Rust executable runs directly without Go or a PATH lookup.
Accept an optional leading --rust for existing explicit local invocations. Reject
--go, unsupported remote/profile options, unknown and repeated arguments safely;
never invoke another client or substitute demo for a failed live connection.
Existing local flags, seven workspaces, Lab layout and keyboard behavior remain.

IDENTITY-1: --version prints the product build version and revision without
terminal or runtime initialization. Ordinary builds identify as dev (revision
unknown); the Cargo crate version is not a release claim. Build-time
SERVICE_LASSO_TUI_BUILD_VERSION and SERVICE_LASSO_TUI_BUILD_REVISION must appear
as a pair, with a bounded public version and full lowercase Git revision.
Invalid or partial metadata fails the build; a date-based release tag must end
in the matching seven-character revision. Environment changes invalidate the
embedded metadata on rebuild. Release packaging adoption is a separate gate.

HELP-1: -h/--help prints native usage without connection environment reads.
Informational commands must reject conflicting/unknown trailing arguments and
never print argument values or environment credentials.

PROOF-1: Rust formatting, strict lint, workspace tests and native build; direct
executable tests with PATH empty, poisoned connection settings and credential
canary; Linux PTY navigation across seven demo workspaces and offline setup,
terminal restoration. No active Core writes or release/promotion.
