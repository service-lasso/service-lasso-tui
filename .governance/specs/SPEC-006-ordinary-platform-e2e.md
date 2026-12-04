# SPEC-006: Platform terminal E2E

Issue #44, extends SPEC-005 to Windows and macOS.

- PLATFORM001 Windows: Python 3.12 AMD64 with hash-pinned pywinpty 3.0.5
  (`scripts/requirements-conpty.txt`); wait for UI readiness, run the same key
  checks as Linux and require a real wait status. Forced cleanup fails the run.
- PLATFORM002 Privacy: private roots use Core's shared private-directory helper
  (protected current-user+SYSTEM DACL on Windows). Child HOME/APPDATA/temp stay
  inside that root. npm is invoked through `process.execPath` and npm-cli.js.
- PLATFORM003 CI: `.github/workflows/local-e2e.yml` runs Linux, Windows and a
  macOS job.
