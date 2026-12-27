# #380 · Linux x64 Rust-only development archive

## A1 · Packaging
Build locked Rust sources at the exact clean development revision. Embed
the revision and matching candidate version. Stage one regular executable
named service-lasso-tui under the established archive naming convention.
Bind evidence to the revision, archive and payload. Do not invoke a Go
launcher or change release workflows and catalog pins.

## A2 · Verification
Check a bounded, closed USTAR inventory and pinned archive and executable
digests before executing a private copy. Reject identity drift, altered
payload, hidden or duplicate members and noncanonical archive metadata.
Verify canonical and --rust launch with empty PATH plus real PTY keyboard
and restoration tests on Linux x64. Preserve #374, #375, #376, other hosts,
installed client trials and owner publication gates.
