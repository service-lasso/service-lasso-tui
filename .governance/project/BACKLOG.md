# Backlog

Current state: the TUI is a plain operator/v2 terminal client, released as an
early operator TUI (GA `2026.12.4-e107d21`). Stable releases publish from
`main`; candidates are dispatched from `develop`. Full status, evidence and the
CLI/Service Admin comparison: [`docs/parity-matrix.md`](../../docs/parity-matrix.md).
Parent tracker: #159.

## Done

- #164/#167: removed the native-owner release gate and scoped-release scaffolding.
- #172: candidate workflow uploads to a draft and then publishes.
- #174: removed native-entry/native-owner code, the Core-entry build variant, toolchain overlay, libsepol and stale gate docs.
- #177/#180: stamped `service.json` release asset and lifecycle real-Core E2E.
- #178/#179: Go 1.26.11, `golang.org/x/sys` v0.50.0 and Apache-2.0 LICENSE.
- Operator/v2 only (#78-#82); Stack Monitor, Service Details, Logs, typed Config, Setup, Declared Actions, Updates and Removal forms, pinned-release update (#96-#158).

## Open, in priority order

1. Core: populate the empty operator/v2 projections (graph, variables, endpoints, health history, history, inbox, queue, audit): service-lasso#2065.
2. `--version` flag: #183 → SPEC-001 KRT-008 (implemented; PR #194 verifies source and stamped binaries).
3. `?` help overlay and sidebar placeholder clean-up: #184 → SPEC-001 KRT-009.
<<<<<<< HEAD
4. Command palette: #185 → SPEC-185 PAL-1..4.
5. Lifecycle cancel real-Core E2E: #186. Windows ConPTY lane stability: #187.
=======
4. Command palette: #185.
5. Lifecycle cancel real-Core E2E: #186. Windows ConPTY lane stability: #187 → SPEC-187 CONPTY-1..4.
>>>>>>> origin/develop
6. Themes and high contrast: #188.
7. Admin parity screens: Security, MCP, Telemetry, Network, Installed #190; fleet actions and recovery #191; terminal attach #189.
8. Phase 4 (Secrets Broker read-only, catalog install, instance picker): #192.
9. Keep the local Core E2E lanes (`docs/local-e2e.md`) green on Windows and macOS; follow Core operator/v2 additions as they ship.
