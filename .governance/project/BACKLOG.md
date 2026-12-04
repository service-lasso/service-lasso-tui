# Backlog

Current state: the TUI is a plain operator/v2 terminal client. Stable releases
publish from `main`; candidates are dispatched from `develop`.

## Done

- #164/#167: removed the native-owner release gate and scoped-release scaffolding.
- #172: candidate workflow uploads to a draft and then publishes.
- #174: removed native-entry/native-owner Go and C code, the Core-entry build
  variant, toolchain overlay, libsepol and stale gate docs.

## Open

- Keep the local Core E2E lanes (`docs/local-e2e.md`) green on Windows and macOS.
- Follow Core operator/v2 additions (log issuance, metadata revisions) as Core ships them.
