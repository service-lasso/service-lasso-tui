# Development · #382 · Native archive host qualification

## H1 · Candidate format
Extend #380 without changing production workflows. Preserve single
canonical names, USTAR on Linux/macOS and ZIP on Windows. Match Linux
amd64/arm64, Darwin amd64/arm64 and Windows amd64 host OS, architecture
and executable image. Require the exact source identity and inventory.

## H2 · Proof
Require a real host build, extracted version and help without a wrapper,
negative platform and inventory checks, and Linux PTY tests. Keep the
read-only PR workflow separate from release and catalog admission. Cross
checks never substitute for a host run or full #374–376 parity.
