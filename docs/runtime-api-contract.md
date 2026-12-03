# Historical compatibility-v1 runtime API contract

This route table describes the historical v1 compatibility client. It is no
longer selectable: `service-lasso-tui` defines no `--compat-v1` flag (issue
#161). The operator-v2 client follows the separately selected contract and remains subject
to complete current Core/TUI integration and native acceptance. The compatibility
client targets Service Lasso Core `develop` HTTP contracts. It sends
`SERVICE_LASSO_API_TOKEN` only as `x-service-lasso-admin-token`; no token is
accepted on the command line, rendered, or included in errors.

| Workflow | Core route | TUI status |
| --- | --- | --- |
| Connectivity | `GET /api/health` | Implemented |
| Service list and detail | `GET /api/services` | Implemented |
| Install/config/start/stop/restart | availability, preview, and durable-operation routes below | Implemented after an explicit `y` confirmation |
| Reload | No durable operation contract | Unavailable; the TUI never calls the retired synchronous service-action route |
| API capability discovery | `GET /api/runtime/capabilities` | Implemented; public Core metadata route |
| Setup status | `GET /api/setup/status` | Implemented; public Core metadata route, bounded display only |
| Runtime identity | `GET /api/runtime/instance` | Implemented; regular runtime authentication, status and phase only |
| Completed declared action runs | `GET /api/services/:serviceId/actions` | Core contract available; TUI implementation pending |
| Action run | `POST /api/services/:serviceId/actions/:actionId/runs` | Core contract available; TUI implementation pending |
| Durable operation progress/cancellation | `GET /api/operator/lifecycle/operations/:operationId`; advertised cancellation route | Implemented against Core `55848ec`; exact-source acceptance remains required |
| Permission-aware action availability | `GET /api/operator/lifecycle/services/:serviceId/availability` | Implemented against Core `55848ec` |
| Persistent operation reconciliation binding | Core #1553 server-issued validated opaque actor/client/instance context | Blocked. The adapter is fail-closed; no URL/profile/token-derived binding is persisted. |
| Operator inbox | `GET /api/operator/inbox?limit=20` | Implemented; regular runtime authentication, title/severity/state/timestamp only; no detail or mutation route |
| Service health history | `GET /api/services/:serviceId/health/history` | Implemented; regular runtime authentication, transition count only |

Set `SERVICE_LASSO_API_URL` or pass `--api` to target a runtime. The default is
`http://127.0.0.1:17883`. Connection errors are displayed in the TUI and can be
retried with `r`; they are never presented as healthy runtime state. On a
non-2xx response ordinary errors expose only the fixed safe method, route and
HTTP status. Current unrun source privately retains the actual returned response,
body, bounded `io.ReadAll` bytes and read/close failures behind the failed request;
it never renders or serializes that private observation as ordinary error output.
The existing 1 MiB plus one read remains partial when the body exceeds that bound;
it proves neither complete response capture nor durable/native custody, ACK,
finite retention lifetime or whole-runtime budget. Reconciliation retains the
same partial private observations within its existing 4096-plus-one bound;
genuine 404 endpoint absence remains useful and reads no body. Complete capture
and downstream semantic-refusal continuity remain unfinished. Redirect responses
also fail closed and are never followed, so an operator token cannot be sent to
another origin or a downgraded transport.

Core is authoritative for authentication, permissions, confirmation, auditing,
idempotency, and lifecycle execution. The TUI sends no automatic lifecycle
retry and does not substitute direct host control when a Core capability is
missing.
