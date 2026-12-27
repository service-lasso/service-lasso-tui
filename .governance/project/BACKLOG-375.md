# #375 · Rust managed terminal

Active, feature/375-rust-terminal from current develop b3417c1.

- SPEC-375 TERM-1: closed transient local transport and private viewer/control owner.
- TERM-2: explicit enable/input/resize, reserved detach/quit and retired/stale refusal.
- TERM-3: bounded owned cells, continuity/gap/final-output and host-control containment.
- PROOF-1: protocol/Go reference/ownership negatives before UI adoption.
- PROOF-2: actual Core/client/native keyboard, host and SSH evidence separately gated.

Core #2551 owns missing operator/v2 terminal HTTP adapter; exact inventory is
TERMINAL-CONTRACT-375.md. Core native PTY tests and generated commands HTTP do not
prove it. #373 profiles is merged; #374 durable mutation custody is independent
pending integration. #280 SSH/terminal robustness remains separately tracked.
No source/client/host/release readiness inferred from this specification.

Checkpoint1: metadata-only Client transport/closed DTOs and immutable consuming
probe; 58 locked SDK tests incl6 terminal cases and strict workspace Clippy/fmt
pass on Linux. No viewer/input/UI/native adapter adoption. See
evidence/375/metadata-transport.json.

Checkpoint2: private cancellable read-only session/viewer, whole-page output
admission, gap/final-output continuity and once-only confirmed/local-only detach.
66 locked SDK tests incl8 viewer and6 metadata cases plus strict Clippy/fmt/build
pass on Linux. No input/controller/UI or actual Core adoption; see
evidence/375/readonly-viewer.json.

Checkpoint3: private input-preview challenge admission only, exact Go binding,
effect, scoped IDs, phrase and dual viewer/deadline constraints. 68 locked SDK
tests and strict workspace Clippy/fmt pass on Linux. Preview grants no input
authority; explicit enable/controller/input/resize and actual Core proof remain
outstanding.

Checkpoint4: explicit private controller enable/input/resize/disable SDK only.
Approval consumed before send, dual monotonic/wall deadlines, whole closed ACK
admission, no input resend after uncertainty, local discard before cleanup and
actor retirement fences. 74 locked SDK tests and strict workspace Clippy/fmt
pass on Linux. No UI, native Core compatibility or other-host claim.

Checkpoint5: test-only consuming probe adds control mode (one explicit preview,
enable,36x120 resize and bounded input, then bounded witness and confirmed
disable/detach). No raw bytes or private grants printed; effects/UI flags remain
false. Built/linted locally; awaiting actual Core #2551 fixture qualification.

Checkpoint6: staged private bounded cells, UTF-8/ANSI decoder and supported key
allowlist/zeroizing queue. Seven focused tests pass; existing workspace suite,
unchanged Go screen reference suite and strict workspace Clippy/fmt pass.
Unicode15 printability is checked across all codepoints against unchanged Go;
checked-in Rust facts need no Go at product build/runtime. Dependencies already
locked are direct imports only. No private screen is wired to UI yet; actual
Core, keyboard, native host and SSH qualification remain pending.

Checkpoint7: dormant single serial attachment worker with metadata-only snapshot,
private locked cells/queue, immediate retirement and explicit join. Five actual
generated-HTTP concurrency tests pass, including delayed metadata/output,
in-flight enable→disable and bounded unconfirmed cleanup. Full locked workspace
passes; strict Clippy/fmt passes. Cleanup has a two-second deadline, ordinary
reads retain eight seconds. Reader context/selection and UI wiring are not yet
activated; no native Core, keyboard or host qualification inferred.

Checkpoint8: terminal Session/Viewer can compare the original admitted
Connection's four opaque context bindings through the same local cancellable
transport. Context uses its exact closed envelope and4096-byte cap; normal
Client context decoding is reused unchanged. Three focused tests, full locked
workspace and strict Clippy/fmt pass. This is GET-only support; production
owner context/selection gating and UI opening still await wiring/proof.

Checkpoint9: dormant private Pending start/retirement handoff. Production owner
constructor requires an admitted Connection and checks context before metadata
and after attachment; the unbound constructor is test-only. Nine owner tests
pass including drift at both fences, cancellation during the context GET,
retired-before-start and once-only close across stale handles. Full locked
workspace and strict Clippy/fmt pass. Reader dispatch/UI remains unwired.

Checkpoint10: Reader has a separate private terminal-start instruction (outside
generic Query/fetch/projection/custody), original admitted context handoff and
metadata-only acknowledgement. Demo/unadmitted/stale/retired starts refuse; ack
cannot mark login successful or postpone inventory refresh. Four generated HTTP
Reader tests, full locked workspace, strict Clippy/fmt/build and the existing
normal-client PTY regression pass. UI opening remains the next checkpoint; no
managed-terminal keyboard/native Core/host qualification inferred.

Checkpoint11: private control requests have issued/completed metadata serials,
so unrelated output cannot complete a pending preview. Disable remains pending
through its actual ACK, blocks newer grants and discards earlier queued work;
repeat disable is locally idempotent. Ten owner tests, full locked workspace
and strict Clippy/fmt pass, including real output→preview→cancel barriers and
fresh preview after confirmed disable. No UI/native HTTP qualification yet.

Checkpoint12: an admitted closed authentication_required response locally
retires the original actor before any automatic terminal cleanup. Actual HTTP
input-refusal test proves later reads, enable/control and cleanup cannot send
its previous credential. This is local retirement only, not issuer revocation.
Full locked workspace and strict Clippy/fmt pass; native HTTP/UI gates remain.

Checkpoint13: private managed View renderer/key controller (no App entrypoint
yet), two widget tests at80x24/120x36 prove styled owned cells, host-payload and
lease omission, immediate clear, demo no-start and reserved/small-screen exit.
Positive attachment/cleanup metadata distinguishes failed admission from actual
unconfirmed detach; denied metadata retains its admitted static reason without
POST. Full workspace/strict Clippy/fmt pass. Go fact generator is ignored by
ordinary Go package builds and manually reproduces checked-in Rust facts.
Native Core HTTP, production keyboard, other hosts/SSH remain unqualified.

Checkpoint14: current loaded Service Details Terminal tab now owns the private
View entrypoint, original Reader handoff and suspended ordinary inventory work.
Selection/source/auth loss, reserved exits and App/View drop retire and join the
original owner; demo keys produce no live request. Three App admission tests and
one real generated-HTTP drop test join the existing 23 focused terminal tests.
Full locked workspace (101 TUI tests), strict Clippy/fmt/build and normal-client
PTY pass on Linux. Actual native Core keyboard and remaining host evidence are
still outstanding; immutable Rust and unchanged-Go client HTTP proof is separate.

Checkpoint15: first actual generated native keyboard run exposed shared async
HTTP pool affinity to the idle Reader current-thread runtime. A retained real
keep-alive regression fails before correction and passes with an independent
terminal pool built by the identical centralized no-proxy/no-redirect/no-retry
policy. Original actor, credential recipient and cancellation fences remain.
Four context tests, full locked workspace and strict Clippy/fmt pass; retrying
actual keyboard proof remains required. Failed generated proof root retained.

Checkpoint16: actual Linux native keyboard reached confirmed input and resize
at both sizes; 80x24 completed independent effect/readback and full drain. The
120x36 Ctrl+] detach exposed crossterm's legacy 0x1d→Ctrl+5 mapping. Reserve that
alias alongside enhanced-protocol Ctrl+] (never forward either), including
undersized exits; focused terminal tests and strict Clippy pass. Both-size full
proof must be repeated and bound to the corrected source before qualification.

Checkpoint17: real production keyboard at80x24 and120x36 against frozen native
Core bfc0dc5e passes read-only entry (typing never forwarded), explicit F2/Enter
input approval, one native accepted witness and actual child geometry, disable,
Esc/legacy Ctrl+] detach, q/Ctrl+C clean exit and exact termios restoration.
Independent second viewer confirms one input and unchanged session; retained
pidfd/image/birth identity proves the same service survives detach. Clean owner
shutdown drains gateway, worker, custodian, service and TUI. Generated-only proof
controller pins binaries before/after; a real surviving-descendant negative
control rejects leader-only cleanup. Receipt binds07e7505/native binary hash.
Failed pre-fix roots remain private evidence. No other host/SSH/catalog credit;
full gap/final-output/expiry/observer/source-change UI scopes remain outstanding.

Checkpoint18: extended real native80x24/120x36 journeys reattach in a fresh App
to the same held launch, explicitly confirm input again, render an actual Core
output-gap warning after the owned child's burst, then drain and display its
private final-tail witness after native exit. Both second App lifetimes restore
termios and exit0; the captured pidfd roster drains before generated cleanup.
The receipt now names capturedActorsDrained precisely. Independent effect count
from the first lifetime remains before the later burst/finish input; no expanded
exactly-once claim covers those distinct actions. No other-host/catalog/expiry/
observer/source-change UI evidence inferred. Controller remains generated-only.

Checkpoint19: both actual native sizes now include real stop/start during a
read-only attachment: old launch pidfd exits, fresh session differs, original
attachment refuses and clears private cells. Only explicit exit/reopen attaches
the new launch. A third App lifetime uses the actual Observer credential and is
denied terminal entry; F2/Enter/typing do not reach the child, independently read
by Admin after Observer exits. All three App lifetimes restore termios and the
captured roster drains. Repeated proof also found a test-only PID-reuse guard
misclassifying a still-listed same-birth zombie; it now compares birth, with a
real unreaped-child regression and duplicate-root refusal. Failed intermediate
roots retained. Exact07e7505/bfc0dc5e binary pins unchanged; no broader host or
catalog/expiry UI claim. Observer4 is the corrected positive receipt.

Pre-PR candidate: Rust guide documents explicit local terminal entry, read-only
and confirmation keys, reserved exits, source change, bounded host behavior and
actual qualification limits. Full locked workspace233, Go tests/vet and normal
client PTY pass; distinct reviews cover all product checkpoints and the generated
Linux proof. Supported-host and #374 integration gates remain before closure.

Checkpoint20: coordinator's combined release proof exposed /proc/exe vanishing
between held birth and image observations during normal TUI exit. Custody now
distinguishes original-pidfd-confirmed exit from missing live observations;
only ENOENT/ESRCH may await that same pidfd for bounded100ms. Invalid/error poll
flags fail, live lookup failure and image/birth mismatch remain failures, and
actually observed children are retained for their own admission. Exit-racing
pidfd kill also requires positive exit confirmation. Five real generated-process
controls cover mid-observation exit, live missing observation, invalid pidfd,
unreaped same-birth zombie and surviving descendant; all pass. Full80/120 native
keyboard proof repeats successfully with the unchanged07e/bfc pins. Earlier
combined failures retained; this fixes the proof controller, not product code.

Checkpoint21: qualification-only catalog child driver staged for Core #2551's
normal catalog Echo callback. Requires exact TUI hash/revision, explicit loopback
and echo-tui, marked0700 owned scratch and new exclusive0600 result. It owns only
its TUI PTYs/pidfds at80/120, proves rendered Echo cells, read-only/explicit resize
approval, Core geometry readback, disable/detach/same-session continuation and
terminal restoration. The calling controller retains Core/service custody and
pins. No child claim of input effect or independent service identity. Three
immutable dependencies must be pinned before/after: catalog_terminal.py,
native_terminal_custody.py and AST-only screen decoder source terminal.py.
AST/help and non-loopback/unmarked-root refusals pass; actual catalog UI run
remains pending reviewed immutable hook. This adds no product runtime code.

Checkpoint22: first actual catalog callback reached healthy installed Echo and
both consuming clients, then the child driver incorrectly awaited Echo's
inspector before selecting Echo from demo/plain/raw/echo-tui Stack rows. Failed
fixture retained by Core owner; no catalog UI pass inferred. Driver now waits
for the real echo-tui row, explicitly filters/selects it, then verifies Overview
and the exact echo-tui private terminal heading before native Echo cells. Freeze
a new reviewed bundle; never rewrite immutable v1. Product binary unchanged.

Checkpoint23: corrected actual catalog callback accepted with signed Core
controller907718e0 and nativeproduct20ab6e12. Both80x24/120x36 pass native Echo
cells, readonly/explicit approval, Core geometry readback, disable/detach,
same available session and TUI pidfd exit/termios restoration. The caller holds
the same native image/pidfd across both, after normal cold install/start, and
checks unchanged SQLite inode on normal restart. Three driver dependencies and
full accepted log hash independently rechecked and copied to owned evidence.
Child input-effect/Core/service-custody fields stay false; caller custody is
recorded separately. Wrapper hard-timeout/signal/orphan-gap fixes have distinct
cli110 PASS and six generated controls, including uncertainty causing failure.
Earlier v1 startup failure retained. No other-host/SSH/expiry UI or GA credit.

Checkpoint24 in progress: separate generated Linux real-timer keyboard gate at
80x24, with original 60s/5m/15m leases. Ordinary 80/120 journey remains unchanged;
new timer source and execution must be reviewed/observed before credit.

Checkpoint24 retained red: the first real preview run displayed the expected
expiry warning/read-only state but attempted the next F2 before the asynchronous
disable ACK. The UI correctly ignored it while disable was pending. Require the
existing `F2 request input` hint before fresh approval, preserving the serial
control fence; retain the failed root and rerun with original timers/product.

Checkpoint25: real timer run2 passed preview/controller/viewer checks, then the
ordinary restart scenario observed closed final output followed by stale detach
cleanup while old cells remained. End-to-end run remains failed. Add deterministic
closed-page/cleanup barrier regressions and clear cells on unconfirmed active
cleanup, preserving confirmed final output and explicit local-detach state.
