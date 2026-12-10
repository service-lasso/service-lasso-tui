# Historical TUI capability matrix

This is the capability matrix as it stood before the current rewrite, retained
with its original text apart from the relative parity-matrix link, which was
adjusted for this directory. It describes earlier compatibility work. The
current matrix is in [`../capability-matrix.md`](../capability-matrix.md).

---

# TUI capability matrix

For the comparison with the CLI, Service Admin and Core, and the open gaps,
see [`parity-matrix.md`](../parity-matrix.md). Published TUI `2026.12.5-f1e17ad`
contains the verified operator reads. Its source-built E2E against Core
`b637eee9491b97f968c0c1d76e572b8a783632ba` renders graph, variables, endpoints,
health history, history, inbox, queue and audit rows and verifies a persisted
favorite. The parity matrix retains that source evidence separately from the
published GA tags and downloaded-asset identity proofs.

The command speaks only Core's operator/v2 contract. Rows below describe the
TUI contract, including the published GA receipt; there is no separate
native-owner or release-qualification track.

| Journey | Behavior |
| --- | --- |
| Overview/detail | Closed service/read DTOs, actor-bound pages, selected service epochs, safe provider text and availability states. |
| Graph | Explicit dependency-to-dependent nodes/edges/groups, split completeness, snapshot/expiry/cursor ownership and no empty continuation. |
| Variables/endpoints | Typed scopes/transports and bounded pages; logical data is escaped at the terminal boundary. |
| Lifecycle | Service-scoped availability plus eight family bindings; original immutable preview, immediate current availability and final fresh trusted context before one POST. |
| Fleet and recovery (develop) | Runtime-scoped start-all and stop-all with ordered preview targets, exact confirmation and durable readback. Selected-service recovery shows redacted history and a guarded doctor action. |
| Managed terminal (develop) | Local service-scoped read-only attachment from Service Details, confirmation-bound input and process resize, reserved detach, bounded output and closed-tail readback. |
| Config | Typed scalar/structured fields; useful files/templates/roots/logical handles; issued catalogs, insertion slots and separate own-entry replacement rosters; exact revision, batch retention and backup policy. |
| Setup/declared actions | Declaration-bound input and family revision; full flat schema table preserving recursive union/object/array/enum semantics, original Unicode payload scalars and finite draft budgets. |
| Updates/removal | Explicit check/download/install controls with exact family tokens; removal retains data and never invents dependent/member authority. |
| Health/history/inbox/queue/audit/logs | Closed kind/status tuples and typed paged data; stable snapshot/source/expiry/cursor/row identity; explicit stale/error states; safe control rendering. Inbox/queue actions retain source revision and exact context. |
| Metadata | Dedicated GET/CAS favorite/layout; omission preserves the other field, explicit null layout reset; fresh read after publication. |
| Operation restoration | Exact saved2 four keys/original canonical-v1 digest, readonly own-ID readback and authoritative root/action before proposed3; exact old bytes/context guards; no lost-ID guessing/replay. |
| Keyboard/rendering | Request/selection/draft/mutation identities, readonly navigation during uncertainty, grapheme editing including CRLF, cell/viewport bounds and escaped rendering without value copyback. |

## Connection and operation requirements

| Requirement | Contract | Status |
| --- | --- | --- |
| `TUI-CONNECTION-001` | Named metadata-only profiles are selected with `--profile`, `SERVICE_LASSO_API_PROFILE`, or the configured default; `p` opens the keyboard selector. | Implemented |
| `TUI-CONNECTION-002` | A `local-admin` profile declares `tokenEnv`; its environment value is sent only as `x-service-lasso-admin-token`. | Implemented |
| `TUI-CONNECTION-003` | Token-bearing non-loopback HTTP is rejected; redirects are not followed and standard TLS verification remains enabled. | Implemented and locally tested |
| `TUI-CONNECTION-004` | Non-2xx bodies are not retained; authentication and permission denials render only method, path, and HTTP status. | Implemented and locally tested |
| `TUI-CONNECTION-005` | Reconnect retains a stale snapshot only for its current connection; switching clears it and discards old asynchronous results. | Implemented and locally tested |
| `TUI-CONNECTION-006` | A non-loopback durable-operation connection explicitly declares `oauth-bearer` and `service-lasso:read` plus `service-lasso:lifecycle:write`. | Implemented client admission |
| `TUI-LIFECYCLE-020` | Availability → Core preview → frozen one-shot durable submit for install/config/start/stop/restart. | Implemented |
| `TUI-OPERATIONS-020` | Actor/connection-bound operation readback with terminal and unknown-after-crash display; only advertised cancellation is offered. | Implemented |

Builds and tests: `go test ./...` on Linux, Windows and macOS in CI; release archives for win32-amd64, linux-amd64/arm64 and darwin-amd64/arm64.
