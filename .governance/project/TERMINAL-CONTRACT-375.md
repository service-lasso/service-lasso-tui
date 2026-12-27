# #375 / Core #2551 · Existing managed-terminal HTTP contract

Sources: TUI b3417c175ef28fb961f21e1c7fe0c9ed8749fb63,
`internal/api/operator_terminal.go` (complete client); `internal/app/operator_terminal_*`
(private owner, keyboard, cells); SPEC-189. Reference Core a39e181a837a7b8350ed5851c858b4a566061beb,
`src/server/operator-v2-terminal.ts`, `src/runtime/auth/operator-terminal-headers.ts`,
and `src/server/index.ts` terminal route. The Rust API in that source has no terminal
adapter. `rust/core/tests/terminal.rs` proves native Runtime PTY only; commands.py
proves declared commands, not these routes. The first #375 consuming probe implements metadata GET only; no viewer/input/UI proof yet.

All routes below prefix `/api/operator/v2/services/{id}/terminal` and return
HTTP200 with existing operator/v2 envelope `{contractVersion,requestId,generatedAt,data}`.
All DTO objects are closed; missing required nullable fields differ from absence.
No terminal content or credential belongs in generic operation records or audit.

| Method/suffix | Exact request | Data fields |
|---|---|---|
| GET empty | No body/query | serviceId,sessionId(nullable),generation,availability,rows,cols,sequence,closed,readOnly,inputAllowed |
| POST /attach | `{}`; actor credential only | serviceId,sessionId,generation,leaseToken,readOnly,expiresAt,rows,cols |
| GET /output?after=N | Viewer header, no body; one canonical nonnegative safe-integer cursor | serviceId,sessionId,generation,frames,sequence,latestSequence,retainedStart,gap,closed,rows,cols |
| POST /input/preview | `{}`; viewer header | serviceId,sessionId,generation,actionId,planId,effects,expiresAt,confirmation |
| POST /input/enable | `{planId,confirmationId,confirmationResponse}`; viewer header | serviceId,sessionId,generation,controllerToken,readOnly,expiresAt |
| POST /input | `{dataBase64}`; viewer + controller headers | serviceId,accepted,byteLength |
| POST /resize | `{rows,cols}`; viewer + controller headers | serviceId,resized,rows,cols |
| POST /input/disable | `{}`; viewer header | serviceId,readOnly |
| POST /detach | `{}`; viewer header | serviceId,detached |

Credential headers: `x-service-lasso-terminal-viewer` and
`x-service-lasso-terminal-controller`. The admitted actor continues to use its
existing local-admin header or OAuth Authorization. Never accept a lease in URL,
body or as actor identity. Duplicate lease headers and non-allowlisted transport
metadata are refused. GET has no transfer encoding/body; POST has JSON content
type, exact fields, no query and duplicate-key rejection, <=65536 request bytes.

## Binding, authority and deadlines

- Loopback transport only on both admitted client target and server peer/local
  request policy. Preserve Host/Origin and normal actor authorization. Metadata,
  attach/output/disable/detach follow the existing recovery-read/doctor-read
  authorization plus workspace:read. Control additionally requires service:start,
  operator/maintainer/administrator profile and service-lasso:lifecycle:write;
  OAuth control requires guarded mode. See Core index.ts terminal branch for the
  exact authorization chain; do not replace it with mere token equality.
- Leases bind actorId,clientId,serviceId,runtime generation and actual native PTY
  session/launch. A fresh source/root/declaration check precedes every call;
  source changes revoke previews/controller. Old launches/other actor/client
  cannot reuse viewer or controller. No remote/proxy/browser credential shortcut.
- sessionId is canonical unpadded base64url of 24 bytes (32 characters); viewer
  and controller secrets encode 32 bytes (43 characters). Controller != viewer.
  Native internal launch/revision IDs are not automatically this public format.
- Metadata readOnly=true always; available requires supported, sessionId and
  !closed. inputAllowed only while available and policy permits. Geometry1..1000.
  Unsupported declaration: unsupported_capability; configured blocked/expired:
  dependency_blocked. Do not invent a running terminal/capability on unsupported
  native hosts.
- Attach starts readOnly=true, expiry future <=15 minutes. Input preview actionId
  terminal_input_enable, effects exactly [enable_terminal_input], required=true,
  planId `terminal-plan-`+32-byte base64url, confirmation.id
  `terminal-confirm-`+32-byte base64url; phrase `ENABLE TERMINAL INPUT ` followed
  by16 lowercase hex characters. Preview/confirmation expiry identical, future
  <=60 seconds and <=viewer expiry. Enable consumes that one preview and returns
  readOnly=false with controller expiry future <=5 minutes and <=viewer expiry.
- Input enable is an explicit second user action. No durable operation/root or
  idempotency key is involved. Failure/uncertainty never authorizes client resend.
  Disable and detach clear local control immediately, before waiting for HTTP;
  successful Core detach revokes viewer/control without stopping the process.
  Local closure is immediate; unacknowledged cleanup is not remote revocation,
  and a retired actor session never sends its old credential for cleanup. Closed input is
  disabled while retained final output can still drain. Local logout retires all
  later requests; this does not imply issuer token revocation.
- Server retains <=256 transient viewers and single controller per PTY session;
  no lease/challenge/transcript persistence. Authorization/audit completion is
  revalidated before actual attach/enable/input/resize. Audit only action metadata
  (input byteLength/geometry), never bytes, challenge or credentials.

## Output and private ownership

Response bound96KiB, total decoded page output64KiB, <=16 frames. Each frame
exact `{sequence,dataBase64Parts}`;1..22 nonempty canonical strict base64 parts,
<=4096 characters/part and divisible by4; all nonfinal parts exactly4096 without
padding, no CR/LF. Frames consecutive from max(after,retainedStart-1)+1 and final
sequence equals page.sequence. latestSequence>=after; retainedStart>=1 and
retainedStart-1<=latestSequence; gap iff after<retainedStart-1; sequence in
[after,latestSequence]. Empty frames only if sequence==latestSequence. Admit the
whole page/binding before exposing any bytes. A gap resets owned cells and shows
loss. Closed output drains to latest before completion; never forward raw output
or application terminal queries to the host.

SDK input bytes1..48000; UI paste<=2048, private queued input<=4096. Normalize
paste CRLF/newline to Enter, reject nonprint/control payloads; reserve Ctrl+],
Escape, Ctrl+C and F2 for host controls. Local cells bounded80x240,32bytes/cell.
Only supported cursor/erase/style controls are interpreted; ignore OSC clipboard,
title, queries and other host effects. Frames/leases/input/approval stay in the
private serial owner; UI events carry metadata/status only. Stale UI epoch or
retired client cannot restore data/control. Do not use generic request observation
or durable custody for terminal traffic.

## Planned consuming proof and source ownership

Client-owned files planned: lasso-core terminal transport/closed DTO modules and
protocol tests; lasso-tui private attachment/cell parser and Service Details wiring;
owned PTY fixtures. These are not implemented or qualified by this inventory.
Actual consuming probe will bind immutable source/binary hashes when ready.
Require generated Echo or pinned PTY fixture: metadata/attach/read-only denial,
preview/enable/input, resize, final output, detach/service continuity, explicit
reattach, stale generation, observer denial, foreign actor/source and no replay.
No actual TUI adoption until Core #2551 HTTP + consuming client + native keyboard
proof. Native Runtime tests remain a separate prerequisite, not a substitute.

## First client checkpoint · metadata only

`Client::terminal_metadata(service)` now uses a separate transient transport and
closed DTOs. Public metadata owns its original actor retirement channel; there
is no attachment/control capability in this slice. `terminal_contract_probe`
example mode `metadata` consumes private TERMINAL_TEST_ORIGIN,
TERMINAL_TEST_ADMIN_TOKEN and TERMINAL_TEST_SERVICE (demo or echo-tui), and emits
only bounded metadata plus effectsVerified=false/uiVerified=false. Immutable
helper pin and local proof limits: evidence/375/metadata-transport.json. Actual
Core #2551 HTTP, viewer protocol, UI and native-host proof remain pending.

## Read-only viewer checkpoint

`Client::terminal_session(service)` creates a private cancellable owner before
network work; its metadata is bound to the original actor watch. `attach` consumes
that metadata, returns a noncloneable private viewer and rejects another Client
even at the identical endpoint/credential. Output callbacks receive only whole-
page-admitted borrowed bytes; returned output is metadata only. `detach` clears
local authority first and distinguishes confirmed acknowledgement from local-only
closure; actor retirement never sends an old credential for cleanup.

Probe mode `viewer` uses the same private environment plus
TERMINAL_TEST_EXPECT_TEXT (bounded known fixture witness), reads without printing
frames and requires confirmed detach. It reports effectsVerified=false and
uiVerified=false. Immutable helper/evidence: evidence/375/readonly-viewer.json.
No controller, process resize, ANSI renderer, actual HTTP/native UI qualification
or automatic retry is supplied by this checkpoint.
