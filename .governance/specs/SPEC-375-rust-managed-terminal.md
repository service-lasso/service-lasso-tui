# Development · #375 · Rust managed terminal

Active. Port the existing SPEC-189 TER-1..4 and unchanged Go managed-terminal
contract to native Rust. Parent Service Lasso #2379; SSH/host robustness #280.
Base develop b3417c1 includes #373 profiles/session retirement. #374 remains
separate and owns durable mutation custody; final UI integration must compose it.
Core #2551 owns the missing native operator/v2 terminal HTTP adapter. Native
Runtime PTY tests alone do not qualify this frontend or its HTTP contract.

## TERM-1 · Trusted transient transport

Use only an already admitted loopback Core connection, its current actor and
local session retirement. Preserve verified TLS, no proxy/redirect and bounded
request timeouts. Metadata starts read-only; unavailable/denied/source failures
remain explicit. Validate closed object-only DTOs, exact service/session/generation,
canonical opaque credentials and fresh bounded deadlines. Viewer/controller
headers, approval and raw I/O live only in one private serial attachment owner.
They never enter generic observations, durable operation custody, UI completion
messages, Debug/error chains, profile files or logs. Use the existing Go routes,
DTOs, limits and confirmation semantics inventoried in TERMINAL-CONTRACT-375.md.

## TERM-2 · Controlled input and lifecycle

Open from the currently admitted Service Details selection under the existing
Go draft/selection prerequisites. Attach read-only; F2 separately previews input
access, Enter explicitly confirms; F2 disables/discards queued input. Forward only
supported keys and bounded paste while a fresh controller is enabled. Resize the
process only with that controller. Ctrl+] and Escape detach immediately; Ctrl+C
retains host quit/cleanup. Retire immediately on selection/connection/actor change,
local logout, expiry, binding change, close or failure. In-flight/stale results
cannot restore control or private screen state. Refused/uncertain input or resize
is never retried automatically; release local control and request disable.
Detach does not stop the service. Local closure is immediate; unacknowledged
HTTP cleanup does not prove remote revocation. After actor-session retirement,
never send the previous credential for cleanup. Reattach always obtains fresh metadata/leases.

## TERM-3 · Owned screen and continuity

Admit an entire output page before consuming frames. Preserve exact sequence,
retained-start/gap semantics and page limits; display loss and reset private cells
on a gap. Closed output drains to latest sequence with input already disabled.
Render bounded cells (80 rows, 240 columns, 32 bytes/cell), split UTF-8 and supported
cursor/erase/style controls locally. Ignore host effects, OSC clipboard/title,
queries, terminal responses and unsupported controls. Never write raw output to
the host terminal or back to the service. Private input queue <=4096 bytes, paste
<=2048 bytes; no arbitrary key/control forwarding or persisted transcript.

## PROOF-1 · Protocol and ownership

Prove exact request shapes/header routing and malformed, stale, denied, expired,
retired, redirected and remote refusals with private sentinel values. Compare
unchanged Go/reference behavior. Prove serial ownership, cancellation/join,
no stale completion, no automatic input resend and bounded buffer disposal.
Keep metadata-only outcomes separate from private frames and credentials.

## PROOF-2 · Actual product and hosts

Use generated Core services and actual Rust client/UI: read-only open, explicit
input preview/enable, Echo input, resize, gap/final output, disconnect, reattach,
continued service after detach, denied observer/control and old-generation refusal.
Exercise 80x24/120x36 on Linux and supported native macOS/Windows terminals without
Go at product execution. Keep SSH #280, mouse/OSC52 host copy/color fallback and
terminal restoration evidence distinct. Backend, native-host and integration gaps
remain explicit until measured. Spec/typed tests or a mocked server are not
actual Core, UI, cross-host, release or GA proof. Normal reviewed/check-gated PR
targets develop; no release/publish/default change is authorized.

### Real timer keyboard qualification
A separate generated Linux `--expiry` run uses the unchanged real 60-second
preview, five-minute controller and fifteen-minute viewer leases. Keep the live
PTY/native process under original custody while wall-clock time actually passes.
Expired preview Enter must return to read-only and require a fresh confirmation;
expired controller must lose input before fresh explicit approval; expired viewer
must become unavailable and clear private cells. Preserve ordinary keyboard
journeys and independent effect/readback/cleanup assertions. No shortened timers,
clock injection, other-host, SSH or catalog expiry credit follows.

### Closed-output cleanup authority
A legitimate final output page may retain its cells while the original viewer
finishes cleanup. If cleanup then reports changed/expired/denied/unconfirmed
attachment, or only local retirement after actor loss, an active closed view
must discard private cells and become unavailable. Confirmed same-session
cleanup preserves final output. Never grant a new viewer/control or retry input
from either outcome. Preserve explicit user-detach state and once-only cleanup.
The real expiry run2 exposed a closed-page/stop-start cleanup race; retain that
failed run and reproduce the exact phase transition before correcting it.

### Hosted deadline test scheduling correction

The Windows run 52040611374 / job 160908204648 constructed a 61-second
negative before several HTTP fixtures; elapsed fixture time could admit it
legitimately. The HTTP far-future refusal now exceeds the bounded fixture runtime.
A fixed-now check independently covers expired, zero, 59.999, 60, 60.001 and
61-second boundaries using the unchanged production arithmetic. This grants no
additional host evidence; the corrected native Windows run remains required.
