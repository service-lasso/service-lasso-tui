# SPEC-358 Rust Lab browse workspaces

## 1. Catalog cards
CAT-1: Tabs in Catalog use the Rust Lab responsive package card grid, with real row name, version, description and state. Arrow navigation follows grid columns; selected cards remain visible. Enter/v and mouse read buttons inspect the selected record without inventing an operation.

## 2. Infrastructure and Administration
INF-1: Infrastructure uses horizontal metadata cards, a 63% list and a persistent Inspector, preserving selection/filter/scroll and read details. Missing measurements never generate charts.
ADM-1: Administration uses the Lab page-specific column headings, contextual rows, selected-record inspector and readable metadata dialog. Runtime mutations remain in existing Core-owned guarded workflows.

## 3. Truth and proof
LIVE-1: Only loaded Core records reach live cards. Unsupported sources retain explicit unavailable state; offline examples stay confined to demo. No synthetic history or inferred health.
PROOF-1: Render every tab at 80x24, 128x39, 240x54, exercise last selection, filtering, refresh identity and inspect dialogs; assert bounded hit targets and missing-source isolation. Run Rust formatting, tests and build. Render proof is distinct from live Core execution.

## 4. Existing Core metadata admission
META-1: Broker reads `/api/operator/v2/secrets-broker` using the bounded projection contract. Only provider, namespace, reference, status and consuming service IDs reach display; unknown fields including secret values are discarded.
META-2: Instances reads `/api/operator/v2/instances`. Only local instance identity, name, status, safe loopback origin and last-seen reach display. This does not connect or forward credentials. Denial and malformed origins fail closed.

## Candidate evidence
- `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo build --locked --workspace`: pass on Linux.
- `python3 tests/terminal.py <debug binary>`: pass (controlled HTTP runtime harness, not installed Core qualification).
- 78 per-tab rendered frames at 80x24, 128x39 and 240x54 retained in coordinator-owned `wt/tui-358-evidence/frames`; screenshot visually inspected for Catalog at 128 columns.
- Default tab 4–7 panel corners and RGB independently extracted from a disposable copy of sibling `lasso-lab-rust`, including selected-card background. Other panel references retained.
- Remaining absent Rust data contracts: Catalog updates/register/sources, Infrastructure storage/certificates, Administration startup/diagnostics. Explicit unavailable presentation remains. No synthetic charts are introduced in live mode.

## 5. Activity and nested administration
ACT-1: Retained activity uses the Lab timeline and Context split, retaining real timestamps/state and scoped related records. Live logs uses the full-width table and bottom detail dock. Core reports stream rather than severity; label STREAM explicitly and never count stderr as errors.
ADM-2: Security/Access, Broker and MCP open nested metadata tabs through Enter/v or read clicks. Tab/ShiftTab and clickable tab labels navigate; arrows and row clicks select admitted records. Missing mappings, assignments, RAM files, client-role matrices and confirmations remain explicitly unreported; never infer a grant, resolve a value or run a tool.

### Package-operation contract gaps
The current Rust client has guarded service lifecycle preview/confirmation/readback. It has no admitted package-install or registration mutation client. Core has a registration availability/preview/execute API, which requires a separate app-owned form/preview/confirmation integration; a card read cannot substitute for it. Catalog rows do not report candidate version/source/signature. Package cards therefore offer Read details, never fake Install/Register success.
