# SPEC-191 — Fleet actions and recovery

Issue #191, parent #159. Active. Extends SPEC-001 KRT-004 using Core
SPEC-2066 (FR-1 through FR-5) and the Core-owned operator/v2 API.
The Core contract landed in [Core #2094](https://github.com/service-lasso/service-lasso/pull/2094).

- FR-TUI-1: Start all and Stop all discover current runtime availability.
  Preview names the actual targets in execution order and discloses the
  applicable fleet effect. Execution requires a fresh bound preview and
  explicit confirmation. The runtime has its own scope.
- FR-TUI-2: Core owns the operation. Accepted fleet actions use durable
  operation readback with the same reconnect safety as service actions.
  Render only the runtime's projected outcome, including failure and stale
  previews. Show cancel only when advertised by Core.
- FR-TUI-3: Recovery shows bounded Core history for a selected service.
  A doctor run uses the existing service preview, confirmation, execute and
  readback flow. Only the structured projection is rendered. Disabled and
  denied capabilities show the corresponding operator state.
- FR-TUI-4: Resolve design §13 question 4 with separately previewed and
  confirmed stop-all and start-all. The second action uses a new live
  preview. There is no compound restart or automatic second action.
- FR-TUI-5: Unit coverage checks closed DTOs, scope, stale/declined
  confirmation, state transitions, readback and safe rendering. Ordinary
  keyboard real-Core E2E runs in POSIX PTY and Windows ConPTY on owned runtimes
  and verifies durable processes, execution order and doctor history.
