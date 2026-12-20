# SPEC-332 · Released Rust operator

Active for #332. This supersedes the source-only packaging boundary of SPEC-312.

1. Publish each supported platform archive with the existing provider executable
   and its matching native Rust sibling. Build both from the exact same checkout
   with locked dependencies. Keep archive names, checksums and service manifest.
2. The provider accepts --rust as the first argument. An installed Core may
   request Rust for a plain local launch via SERVICE_LASSO_TUI_CLIENT=rust.
   Preserve Go for explicit --go, Go arguments, profiles and remote login.
   Validate the adjacent Rust executable against the digest linked into Go
   before forwarding terminal IO, environment and status. Never fall back on error.
3. Exercise both release paths on native runners, validate archive membership,
   version, help, digest rejection and a Linux PTY. Preserve direct Go E2E.
