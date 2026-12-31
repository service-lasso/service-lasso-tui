# #374 staged parity inventory

Qualified immutable UI proofabb089f6; later scoped source/format checkpoints follow below. Candidate Linux actual UI/client proof covers
scalar config/history, selected action/setup, retain-data removal, reload,
Graph/Inbox/Queue, runtime fleet/restart, standalone Doctor, external editor and
original-operation cancellation. These are scoped generated-fixture proofs, not
integrated host or release qualification. Persistent recovery, remaining native
collection/UI qualification and supported host matrix remain open. No PR/closure
claim is made. Seven workspaces remain unchanged.

The table below is the historical intake baseline at develop364d672. Later
checkpoints record implementation/proof and explicit remaining gaps.

| Requirement | Admitted Go surface / source | Rust develop 364d672 | Boundary / planned proof |
|---|---|---|---|
| SERVICE-1 | lifecycle configure/reload: operator_execute.go, operator_validation.go | start/stop/restart present; configure/reload absent | Existing lifecycle availability, preview and one execute; stale/permission/receipt/readback |
| SERVICE-1 | retain-data removal: operator_client.go removal-form, operator_execute.go | absent | Closed retain categories and independent form generation; no forced removal |
| CONFIG-1 | config-form/config-preview: operator_config.go, operator_catalogs.go | read-only detail metadata | Typed scalar/catalog constraints, batches, opaque slot/entry/target/source handles, exact plan and readback |
| CONFIG-1 | backups/diff/restore: operator_config_history.go | absent | Redacted content-only DTOs, bounded diff, restore plan and resulting config/history |
| CONFIG-1 | external scalar editor: operator_config_external.go | absent | User-selected editor and owned temporary public-scalar document; no live user file mutation |
| SERVICE-1 | setup-form/setup_step_run: operator_declarations.go | read-only detail setup metadata | Step revision, force/include-manual, stale refusal and completed step readback |
| SERVICE-1 | action-form/declared_action_run: operator_payload_table.go, operator_payload_selectors.go | read-only action metadata | Closed input tree, references/mixed policy, input privacy, one exact action grant |
| ADMIN-1 | runtime-availability/runtime preview: operator_fleet.go | unavailable controls / runtime reads | Ordered runtime targets, current startup value, exact administrator/maintainer scopes and conditional readback |
| ADMIN-1 | recovery doctor/history: operator_fleet.go | absent | Typed doctor grant and durable redacted recovery history |
| REVIEW-1 | favorite/layout metadata: operator_client.go /meta and operator_types.go | local pin only | Core metadata is separate from local pin; conditional source-revision review and readback |
| REVIEW-1 | Inbox mark_read/set_visibility: operator_reviews.go | read-only | Selected page revision, review, one PATCH and fresh row state |
| REVIEW-1 | Queue acknowledge/defer/plan: operator_reviews.go, operator_execute.go | read-only | Exact page/filter/actor binding, defer timestamp, one action; server plan/phrase for execution |
| RECOVERY-1 | operation cancellation/uncertain record: operator_execute.go and saved/store modules | receipt polling; no advertised cancellation UI | Preserve original custody and metadata-only recovery; no effect replay or live data migration |
| Existing | Catalog install/register/update: SPEC-364 | implemented | Existing exact-tag/readback and guarded operation tests must remain |
| #375 | managed terminal attach/input/resize/recovery | absent | Separate owner; do not duplicate or claim delivery here |
| Browser-owned | Broker reveal/KV write; Security/MCP policy writes: #275/#277 | read-only by design | No secret values/hashes/prefixes; not a Rust capability defect |

Stage 1: typed form/constraint models and cross-contract fixtures, independent of
unmerged auth implementation. Stage 2: normally integrate #373 and wire guarded
reader/UI controllers in bounded groups. Later stages preserve real Core and
supported platform proof; unavailable upstream contracts become owning Core gaps,
never simulated success. Exact implementation/proof state will replace inventory.

Stage-1 checkpoint: `forms::ConfigField` and private typed values/constraints now
match 33 actual untouched-Go admission/set/unset vectors. Malformed/oversized
private inputs are refused; values expose no Debug/Serialize. Strict Clippy and
focused tests pass. This does not expose a mutation route or claim full catalog,
UI, confirmation, Core execution or postcondition coverage. Reference helper and
scope are retained under evidence/374; all remaining rows stay pending.

Stage-2 checkpoint: complete `forms::ConfigForm` catalog rosters and immutable
`ConfigBatch` now match 80 further unchanged-Go reference cases (50 accepted
forms, 16 accepted batches). A fresh form must retain the original service,
definition revision, model epoch and every used grant. Entry edit authority
cannot be substituted with insertion authority; duplicate edits and handle
reuse are refused; ordered catalog capacity is preserved. Tests cover malformed
operation fields and response/request bounds. No HTTP dispatch, UI review or
Core postcondition claim is made by this staged library checkpoint.

Stage-3 checkpoint: selected setup and retain-data removal models now match 37
unchanged-Go form/reference observations (14 forms and 10 selections admitted).
Setup carries empty values and explicit manual/force options with its original
step conditional grant. Removal always retains data and binds original generation
and expected revision. Fresh form identity/grant changes are refused. This is
source admission only; dispatch, typed UI confirmation and actual Core durable
postconditions remain pending.

Numeric conformance follow-up: the field corpus now contains 40 actual-Go cases.
Raw form/selection/batch input checks reject exact decimal magnitudes above the
safe-number bound before float rounding, including response values and bounds.

Stage-4 checkpoint: declared payload flat topology and bounded private JSON now
match 48 actual unchanged-Go schema/payload/overlay observations. Nullable values,
closed objects, numeric enums and complete replacement subtrees are preserved;
root overlays alone may omit required members and root enum. Depth/property/key/
value budgets and private control character preservation are independently tested.
Action-form permissions/reference grants, dispatch, UI and effects remain pending.

Stage-5 checkpoint: action forms and immutable selected inputs match 32 actual-Go
form/input observations (15 forms, 5 selections admitted). Used references must be
issued for that exact action. Fresh permission/schema/policy or used-reference
changes invalidate selection. Authenticated GETs now retrieve all four closed
config/setup/removal/action sources; loopback proves routes and no write. Reader
and UI integration, preview/execute and durable postconditions remain pending.

Integration checkpoint: normally merged #373 b3417c1 is integrated at 66f552b.
Only three append conflicts were resolved, preserving both requirement mappings.
Combined workspace tests and strict Clippy pass. Postmerge #373 launch/profile/
original-terminal proofs pass. Build cache quota was resolved by removing owned
disposable targets and using no-debug, nonincremental local proof builds.

Independent review caught long-decimal float parsing parity. Exact raw spelling
0.4162317740033691008545398 previously projected one ULP differently and refused
a Go-equivalent enum. Observed red tests are retained; float_roundtrip now owns
correct Go/Node parsing. Two new source-reference cases increase schema corpus
to 50 and total reference cases to 239.

Stage-6 checkpoint: Configure/Reload are wired through the existing guarded
lifecycle controller and additive F8/context menu (no navigation key rebinding).
Core fixtures cover denial, wrong effect, exact consuming plan, durable poll,
fresh inventory and false configuration postcondition refusal. Native empty-PATH
HTTP/PTy proof passes at 80×24/120×36 with no replay, private canaries and terminal
restoration. Actual Core/hosted qualification pending; missing families are owned
by Core #2411–#2415 and remain explicitly unavailable until backend evidence.

Exact actual Core checkpoint: explicit normally landed Rust Core b7f4070d2c35ec
8107931673bc6ba4fd60f4bfda plus native TUI f5b25fe passed isolated Configure
through F8, exact confirmation, exactly one execute, actual owned materialized
file and fresh configured inventory. Gateway shutdown confirmed; owned root
removed. Reload is truthfully refused by actual Core source_unavailable before
preview/execute: operator.rs::verb omits reload. Fixture reload behavior remains
separate from unsupported current native backend behavior. The explicit-binary
script service_mutations_core.py is manual proof, not implicit CI acquisition.

Stage-7 checkpoint: service details now admit fully validated source-declared
action schemas/references through the shared closed action type, then discard
all schema values, handles and conditional grants from the public UI metadata
projection. This removes the old empty-schema-only refusal needed before fresh
detail checks for form execution. Existing malformed-detail assertions remain
unchanged; new tests prove valid schemas, private diagnostic exclusion, duplicate
keys and cross-action reference collision refusal. No new write is added here.

Stage-8 checkpoint: ConfigBatch readback distinguishes verified scalar values,
known mismatch, unavailable source and unverified catalog identity. As confirmed
by the coordinator, catalog selectors/handles are revision-bound; same-looking
fresh content is not proof of the old intended target. No path inference or
retry is authorized. Core #2411 owns authoritative catalog receipt evidence.
This pure model checkpoint adds no dispatch.

Stage-9 checkpoint: typed config batches now produce immutable ConfigPatch
previews through config-preview. Before one consuming execute, the client
brackets fresh detail and form admission with the original four-part context;
original definition/generation/epoch/grants and exact phrase/expiry must remain.
Post-dispatch failure is uncertain and cannot replay. Durable scalar readback
reports verified, mismatch or unverified source explicitly. Focused transport
contracts assert exact bodies, no dispatch on drift/wrong phrase and no retry on
terminal mismatch. UI and actual config_patch Core proof are still pending;
service_configure evidence does not qualify this separate family.

Stage-10 checkpoint: explicit default/extended runtime availability and paged
recovery readers match 29 further unchanged-Go observations (7 admitted).
Profile/scope/binding/conditional-grant/startup and redacted doctor-history
validation are closed; malformed/unknown authority is refused. Projection reads
do not negotiate a fallback or grant execution. A test-only contract_probe
example consumes explicit private child environment for actual fleet reads or
config-patch fixture execution. No UI or fleet effect adoption is inferred.
Total reference observations: 268.

Stage-11 checkpoint: the native F8 Configuration fields view edits only admitted
public scalar fields, filters source fields, validates and stages set/unset,
reviews every staged change and retains the exact immutable plan until one
confirmed dispatch. Readonly fields cannot stage; policy refusal retains an
unsent draft for explicit discard. Original typed receipt/readback and custody
rules remain in force. An isolated actual Core #2411 candidate journey at
80×24 and 120×36 proves readonly and launch-policy refusal, wrong phrase denial,
exact confirmation, one execution, fresh monitoring.enabled=true readback,
unchanged source catalog and terminal restoration. Candidate binary hashes are
recorded in the external proof logs; this is not a normally landed Core or
release qualification. Workspace tests, strict Clippy, original terminal.py and
configure/reload fixture journeys pass. History/restore, external editing and
other mutation controllers remain pending.

Next CONFIG-1 increment: closed paged backup/diff/drift readers and consuming
restore plans preserve original revision, backup/current hash and four-part actor
context. Execution brackets fresh source admission, never retries dispatch, and
checks durable operation plus fresh current hash. Actual combined #2411/#2412
fixture qualification stays separate from previous-reader compatibility: the
latter uses only native editor/history/restore writes.

Stage-12 checkpoint: closed backup/diff/drift reads match 45 further actual
unchanged-Go observations (5 admitted), bringing the reference total to 313.
Restore plans are single-consumption, actor/endpoint/revision/hash bound, expiring
and rechecked against fresh detail/diff/context before one dispatch. Durable
readback preserves custody and distinguishes verified hash, mismatch and source
unavailable without replay. Seven focused tests cover malformed source/plan,
wrong phrase, source drift, uncertain dispatch and terminal hash mismatch.
An actual combined Core #2411/#2412 candidate client proof reads a fresh config
form, history/diff/drift, restores the oldest backup, verifies its hash, then
reopens the history-only/native-editor catalog under prior b7f4070d and combined
readers (same hash, three backups). Original source remains unchanged and owners
drain. This model/probe checkpoint does not claim history UI or release adoption.

Next SERVICE-1 increment: selected declared-action/setup plans consume the
original typed selection, original definition revision and conditional grant.
Fresh form policy/reference/schema checks and current detail/context bracket
execution; private input remains absent from diagnostic/receipt projections.
Actual Core #2413 evidence must qualify the client separately from UI controls.

Stage-13 checkpoint: consuming declared-action and setup-step previews bind
original typed selections, definition/conditional revisions and current service
generation/epoch. Exact private input is sent only to preview; fresh form
permission/schema/reference/policy and service/context are checked again before
one execute. Existing durable operation validation/following is retained without
inferring command effects from success. Six transport tests prove exact bodies,
wrong phrase/permission drift/setup grant and step-definition/rerun drift no dispatch, wrong effect/target
refusal and uncertain submission. An actual Core #2413 composed-candidate client
journey proves declared write + failed outcome and setup prepare/finish, with
isolated expected filesystem markers and confirmed owner drain. UI, cancellation
review and broader operation recovery are still pending.

Next SERVICE-1 increment: retain-data removal consumes the original form
selection, rechecks definition/generation/conditional grant and all four plan
effects, sends the required actionId+confirm fields only after exact phrase,
and verifies fresh inventory absence without inferring retained file contents.
Actual #2414 proof must check retained source/recovery in its owned fixture.

Stage-14 checkpoint: typed retain-data removal uses the original immutable
selection, definition/generation/conditional admission, four exact effects and
the additional actionId/confirm fields. Five transport tests cover exact body,
wrong phrase/generation drift, missing retention effect, uncertain dispatch,
pending follow and unavailable postcondition source. A known accepted receipt
is retained when fresh source readback fails; inventory absence/mismatch/unknown
never substitutes for retained-file proof or authorizes retry. Actual Core #2414
candidate client proof passes Observer refusal, removal success/inventory absence,
original source preservation and exact retained recovery manifest with owner drain.
No removal UI or release adoption is claimed by this checkpoint.

Stage-15 proof checkpoint: actual native F8 Reload passes against corrected
Core #2417 candidate with strict shared decoder unchanged: blank confirmation
submits nothing, exact phrase executes once, durable status/fresh inventory
readback succeeds, actual service PID is stable and one owned effect marker is
observed. Initial public reason-code and cancellationSupported mismatches were
reported to Core and corrected there; incompatible submissions were never
replayed. Proof script reload_core.py requires explicit private fixture origin;
external harness records binary hashes and confirmed owner drain. This does not
replace the retained b7f4070d unsupported-reload refusal or qualify a release.

Stage-16 checkpoint: F8 now exposes source-owned declared-action, setup-step
and retain-data removal controls. Inline payloads are typed against the selected
source schema; references require explicit label selection and issued handles
never render. Changing selection/closing retires unsent private drafts. Setup
force/manual flags start false and are explicitly reviewed. Removal shows all
retention categories and four effects before the normal exact-phrase gate.
Five UI tests cover schema validation/private diagnostics, explicit references,
setup controls, denied empty forms and source-bound/paused menu dispatch.
Actual native keyboard #2413 action success/failure and setup prepare/finish,
plus #2414 Observer refusal/admin removal, pass at80×24 and120×36. Expected owned
markers/retained recovery/source preservation are independently observed by the
external fixture harnesses; each effect executes once, no navigation replay,
terminal state restored and all owners drained. Workspace tests/strict Clippy
pass. Config history UI, external public scalar editing, fleet/doctor and review
controllers/cancellation/recovery remain pending; this is not full issue parity.

Next CONFIG-1 UI increment: paged backup history retains exact current/backup
hash, unique row/cursor and bounded continuation ownership. Redacted diff/drift
views never open host paths. Restore preview must still match the displayed
backup/current hashes before its immutable exact-phrase review. Restore receipts
remain distinct and preserve accepted operation custody across hash read failures.

Stage-17 checkpoint: F8 Configuration history pages backups with hash/unique-row/
non-repeated-cursor and128-page bounds. Redacted diffs wrap to the viewport;
restore requires reviewing the supplied projection and matches the displayed
backup/current hashes against the fresh plan. Drift observations never open
host paths. Fresh config form and detail identities bracket restore preview
and execution; dedicated restore receipts preserve operation custody and report
verified/mismatch/unavailable hash explicitly. Three UI tests cover wrapped
review, source drift, duplicate rows and repeated cursors; an additional transport
test refuses fresh-form revision drift before dispatch. Actual native history/
restore at80×24 and120×36 passes exact confirmation, one execute, fresh hash
verification, original-source preservation and history-only previous-reader/
combined reopen (same hash/three backups). Workspace tests and strict Clippy pass.
External scalar editing, fleet/doctor, Activity/metadata and cancellation/recovery
controllers remain pending.

Next CONFIG-1 increment: external EDITOR uses the existing literal argv/no-shell
contract and minimal environment without runtime credentials. Only source-admitted
public scalar values and current staged scalar operations enter a bounded YAML
projection in an owned private temporary workspace. Reject value anchors, aliases,
foreign/missing/duplicate keys, nested collections, tags outside admitted scalar
types, invalid values and changed file identity; return only typed draft changes
for separate server preview/confirmation. Suspension/restoration owns terminal
modes, and editor failure cannot submit a request or rebase source identity.

Stage-18 model checkpoint: public scalar YAML parsing matches60 actual Go
observations (30 admitted), bringing reference observations to373. A bounded
low-level event parser preserves required closed keys, values, tags and integer
semantics without aliases/private collections. Source fields not admitted for
scalar editing never enter projection. Staged values remain typed against the
original form; Rust integer emission roundtrips safe boundaries while retaining
Go's observed scientific-emission defect in evidence. Projection, private
exclusion, staging and size/UTF-8 checks are covered. External editor process/
terminal integration remains pending; next urgent independent step is Graph
metadata client/native+unchanged-Go proof against Core #2429.

Next REVIEW-1 increment: Core metadata favorite/layout retains original service
source revision and actor/workspace context, rechecks advertised CAS admission
and fresh metadata before one patch, then independently reads postconditions.
Local session pinning remains independent. Unknown post-dispatch outcome never
authorizes replay. Core #2429 supplies actual endpoint proof; unchanged Go API
client proof will use an overlay without product source edits.

Stage-19 model/client checkpoint: Core metadata uses consuming source-bound
CAS review plans with original service definition/generation/epoch, source
revision, advertised capability and actor/context checks. One exact patch cannot
replay automatically; fresh metadata verifies the response independently while
allowing the generation advance caused by that write. Known response survives
unavailable readback. Twenty-four more actual Go reader observations (7 admitted)
bring total reference observations to397; six tests cover closed source and
mutation drift/uncertainty/readback. Actual native #2429 Rust Client + unchanged
Go API overlay proof passes favorite/layout/clear, Observer refusal and owner
drain. Graph UI/local pin independence is next and not yet inferred.

Next REVIEW-1 UI increment: Graph M opens explicit Core preference review; f/l/c
are staged only in that modal, while Stack * and F remain local session pins.
CAS requires explicit Enter after review and no manufactured server phrase.
Show native response separately from durable operation receipts and never invent
an operation ID. Actual same-session pin independence and unchanged Go readback
will qualify the UI against #2429 before adoption.

Stage-20 UI checkpoint: Graph M opens Core favorite/layout preferences in a
separate modal. Values stage locally, validated integer layout or explicit clear
is reviewed before one unconfirmed CAS Enter; no server phrase or operation ID
is fabricated. Observer source is read-only. Native same-session proof pins
Stack locally without changing Core, updates and clears Core favorite/layout
with fresh verification, then proves the local pin survives Core favorite=false
and local unpin changes no Core revision. Actual unchanged Go API reads the
result through an overlay. Both80×24/120×36 pass; full locked workspace/strict Clippy and original
terminal/configure/reload tests pass, with source-bound metadata drift checks.

RECOVERY-1 corrective increment: an unknown dispatch must not reenter retained
form reducers or queue a replacement preview, even when no operation ID was
admitted. Closing the modal retains custody and connection/logout lock. Match
unchanged-Go CanClear semantics: terminal unknown_after_crash/interrupted
records are still unresolved; only reads of the original admitted receipt may
continue. A red action-form regression demonstrates the prior reducer gap.

Stage-21 correction and custody checkpoint: the earlier Stage-20 aggregate
workspace PASS report was incorrect: three protected frozen Lab glyph/style
checks failed because a live Core preference hint also appeared in offline
demo. The hint is now live-only; all original Lab records/assertions remain
unchanged and the full locked workspace and strict Clippy pass. Native Graph/
unchanged-Go80×24 and the original terminal suite pass after correction.

The unknown-dispatch form reducer regression was red before the common input
guard and is now green: retained forms cannot queue a replacement preview, and
closing the modal preserves the actor/connection lock. A terminal Core record
is not clearable when unknown_after_crash or interrupted; it retains custody
and only the original admitted receipt can be read. Six legal status/phase
cases preserve unchanged-Go CanClear semantics. No live unknown dispatch was
replayed and no original protected assertion was weakened.

Next REVIEW-1 Inbox increment: read complete bounded pages with unchanged route/
service/filter, unique rows/cursors and internally matching snapshot/revision/
expiry. Mark-read/visibility selections retain original row, page revision,
expiry and actor context; fresh full-page/capability admission precedes one CAS.
Known mutation reply and independent fresh visibility/status readback remain
distinct from durable operations. Core #2430 supplies generated native evidence.

Stage-22 typed Inbox checkpoint: actual Core #2430 generated fixture supplied
30 real failed-restart events, requiring two 25-row client pages. Observer
selection was refused; Admin mark-read, hide and unhide each consumed the original
scope/filter/row/revision/expiry/context through fresh admission and one PATCH,
then independently verified visibility/status. No durable operation ID or server
confirmation plan is fabricated for these CAS reviews. Native UI remains pending.

Closed projection checks and transport custody tests cover foreign/oversized
rows, unknown capabilities, actor/revision drift, discovery denial, expired or
truncated paging, inconsistent snapshots/repeated cursors, failed/mismatched
mutation replies and known acceptance with unavailable postcondition reads.
Locked full Core tests and strict all-target Core Clippy pass. Actual evidence:
/tmp/sl-tui374-inbox-live.log, probe SHA256
085e000ada70ac6322be242c929d631e67b188142bd4d488a5d744c1bdd7c490;
owned generated fixture drained and removed. No live user records changed.

Next REVIEW-1 keyboard increment: Activity Inbox opens a dedicated typed complete
snapshot reader. Display-only explorer rows supply no write grant. Inside the
reader, m reviews mark-read and H reviews visibility, with explicit submit after
full review. Filter reloads retire the previous selection. Unknown dispatch keeps
the shared actor/connection lock; accepted CAS shows actual status/visibility and
separate fresh readback without manufacturing a durable operation.

Stage-23 Inbox native keyboard checkpoint: Activity → Inbox → M opens the typed
complete reader, with m mark-read, H hide/unhide, Tab filters and explicit Enter
submission after review. Filters reload a fresh projection and retire old input;
explorer display records never become grants. Native Core #2430 generated proof
passed at 80×24 and 120×36 with empty PATH, 30 real events, Observer refusal,
mark-read/hide/unhide, no navigation replay and original PTY restoration. Actual
unchanged Go client independently read the 30 resulting rows, exactly one read,
all visible and no hidden rows via an external test overlay (no Go source edits).

Full locked workspace tests (including protected frozen Lab assertions), strict
all-target workspace Clippy and original terminal.py pass. Native binary SHA256
3c8aaad60ff6aa905616f8bb2931b874ec0c48c2bb5a4b94df71b9c3b5810f9f.
Evidence: /tmp/sl-tui374-inbox-keyboard-{80,120}.log,
/tmp/sl-tui374-inbox-keyboard-go-80.log, /tmp/sl-tui374-inbox-ui-workspace.log,
/tmp/sl-tui374-inbox-ui-clippy.log, /tmp/sl-tui374-inbox-terminal.log. All owned
successful generated fixtures drained and removed. Queue/doctor/fleet/external
editor process and remaining recovery scope remain explicit unfinished work.

Next REVIEW-1 Queue increment: retain complete original status/service projection
for acknowledge/defer; preserve original row/revision/expiry/context and require
fresh capability and full projection before one exact POST. Defer is an explicit
public timestamp, not an inferred delay. Known CAS acceptance and independent
readback remain separate from guarded Queue-plan durable operation custody.
Plan preview/execute needs its own closed typed model and native proof before UI
adoption; a nullable planId in a display record never supplies execution authority.

Stage-24 typed Queue review checkpoint: complete status/service pages and original
row/revision/expiry/context now bind acknowledge/defer through fresh discovery
and full projection admission. Core #2431 generated 30 real manual actions; typed
client paging, Observer denial, explicit defer then acknowledge and independent
readbacks pass. Unchanged Go client independently read the final 30 rows, exactly
one acknowledged and none deferred, using an external test overlay.

Actual proof first caught a client path-encoding defect for colon-bearing opaque
row IDs: over-escaping action-demo:manual:29 returned 404 and stayed uncertain.
No uncertain submission was retried. Fresh generated fixtures then passed after
matching Go PathEscape reserved-character semantics, with colon-bearing exact
transport and segment regressions. The same correction applies to Inbox. Two
owned failed Queue fixture roots remain for investigation (HJpgVf and xyaJFS
under /tmp/sl-tui374-queue-*); each owner was closed in finally. Success fixtures
were drained and removed. No live records changed. Full locked Core tests and
strict all-target Core Clippy pass. Queue model is not yet wired to native UI;
guarded Queue plan remains explicitly pending.
Evidence: /tmp/sl-tui374-queue-{core,clippy,live,go-live}.log; probe SHA256
1ff91e6c73bb30d1d9b6c005e56f9668af2e3c03137b9917c89934669a5b1626.

Next guarded Queue increment: only a complete source-owned open row with an
original non-null planId and fresh queue_plan_execute discovery grant may request
Core preview. Retain original status/service/filter/revision/expiry/context and
row across preview and execute. Validate exact service/action/revision/targets,
public effect roster, required phrase and expiry. Execute consumes one original
server plan with exact five fields. Accepted durable receipt keeps original root;
read failures never permit resubmission. Queue acknowledgement and runtime source
postconditions are independently observed, never inferred from an ID or status.

Stage-25 typed guarded Queue checkpoint: select_plan requires the original open
row/non-null plan handle, bounded complete projection and discovery grant. The
server preview and consuming execute retain original status/service scope,
revision, row, expiry and actor. Public effect mapping matches unchanged
operator-v2-queue-plan-id.ts remediation kinds (blocked start, recovery/failed
check, config drift, update), with acknowledge_queue second. Wrong/expired phrase,
malformed target/effect, source drift and mismatched accepted operation cannot
donate custody. Lost dispatch remains uncertain; known accepted receipt survives
unavailable postcondition reads. Only original operation reads may continue.

Actual #2431 generated blocked-start item: preview, exact five-field dispatch,
real service start, Queue acknowledgement and independent runtime/Queue source
verification passed; an additional original operation read preserved the root.
No automatic execute replay. Full locked workspace and strict all-target Clippy
pass, including five guarded Queue custody tests and the original protected Lab
assertions. Evidence: /tmp/sl-tui374-queue-plan-{workspace,clippy,live}.log; probe
SHA256 9372e9ceef51257f89138d5bedf5023c3aec338248bc17d78c1081da22629ae1.
Owned success fixture drained and removed. Native Queue keyboard wiring remains
pending; cancellation, persistence, fleet/doctor and external process editor
remain explicit unfinished #374 requirements.

Next Queue keyboard increment: Activity Queue opens a typed complete source
reader; K reviews acknowledgement, Y stages an explicit defer timestamp, P
requests the original row's guarded plan. Filter reloads retire prior choices.
CAS reviews require explicit submit; guarded plans require Core's exact phrase.
Known operation root, acknowledgement and runtime source postconditions remain
separate; unknown/interrupted custody uses the existing common input lock.

Stage-26 native Queue checkpoint: Activity Queue M opens typed complete rows.
K reviews acknowledgement, Y accepts an explicit public RFC3339 timestamp, P
requests the selected original open row's guarded plan. Tab status reloads retire
old selection. A CAS review requires explicit Enter; a guarded plan requires
Core's exact phrase after all review lines. Known accepted operation and Queue/
runtime source readbacks stay distinct; unresolved custody uses the common lock.

Actual #2431 generated native proof passed at 80×24 and120×36: 31 real actions,
Observer refusal, wrong phrase causing no dispatch, exactly one blocked-start
submission, real runtime start and independent Queue acknowledgement, explicit
defer/acknowledge, no navigation replay and original terminal restoration.
Unchanged Go client independently read the final31 rows/two acknowledged/none
deferred through an external overlay. Inbox regression with unchanged Go readback
and original terminal.py pass on the exact same native binary. Successful owned
fixtures now require close()===true before removal; unconfirmed cleanup retains
state and fails evidence. Full locked workspace (including protected Lab) and
strict all-target Clippy pass. No protected Go/Lab assertions changed.

Native SHA256 d6164c76263a811b0e3b425329374a7e58b195179f0d8add831afa1349f1220e.
Evidence /tmp/sl-tui374-queue-keyboard-{80,120}.log,
/tmp/sl-tui374-inbox-queue-regression.log, /tmp/sl-tui374-queue-terminal.log,
/tmp/sl-tui374-queue-ui-{workspace,clippy}.log. Remaining fleet/doctor, external
editor process, cancellation and persistent recovery remain explicit; this is
not full #374 or installed/release qualification.

Next ADMIN-1 fleet increment: actual Client-bound runtime availability owns a
choice, distinct from raw decoded read DTOs. Preserve runtime revision/generation/
epoch, selected grant, startup state and actor context through preview/execute.
Extended availability may fall back once to the unchanged default GET only for
closed literal invalid_request, matching Go; no retry of writes. Runtime preview
has no service/definition fields, ordered unique targets and one exact effect;
execute has six fields including actionId. Durable runtime receipts retain root
and ordered targets across reads. Start/stop/autostart postconditions use fresh
sources; reload effect has no scalar postcondition and stays explicit unverified.

Stage-27 runtime model and shared-phrase checkpoint: an actual Client-bound
FleetSource (not a decoded read DTO) owns immutable runtime revision/generation/
epoch, selected grant, startup and actor context through one consuming plan.
Runtime previews omit service/definition identity and retain ordered unique
targets; execute has exactly six fields including actionId. Accepted runtime
receipts preserve scope/root/order on subsequent reads. Start/stop/startup are
independently read back; reload has no scalar postcondition and says so.

The extended read falls back once only for a bounded closed literal
invalid_request response. Other, malformed, duplicate, oversized and unauthorized
responses never permit fallback. New tests cover grant/actor/generation/startup
drift, duplicate/empty targets, lost or reordered submissions and accepted roots
with unavailable source reads. Shared legal operation-state logic is unchanged.

An actual unchanged-Go preview check found that prior native Fleet/Queue phrases
used private verb prefixes. My new models had admitted arbitrary nonempty phrases;
this was too permissive. They now require exact action-hyphen prefixes plus32
lowercase hex digits, matching unchanged Go, including rejection of prior
service-runtime_start_all and truncated queue-plan prefixes. Earlier Go evidence
in Stages25–26 covered readback, not preview admission. Core owners corrected
Queue4cb54947 and Fleet53a4d483; no Go validator/assertion was weakened. Actual
unchanged-Go Queue preview plus strict Rust submission/start/ack/source reads now
pass, and strict native Queue keyboard passes again at80×24/120×36.

Actual corrected standalone Fleet proof passed all four actions (startup true
thenfalse), Observer refusal, ordered receipts, scalar readback, same-root reads
and empty-reload unavailability. Unchanged Go independently admitted a fresh
runtime preview and read final runtime operation/startup. No Doctor dependency
was used and no fleet UI qualification is claimed. Native TUI SHA256
f80a2bbe9699d31768b9c77de33b4d2ba00d5dbeaaeb818ba9649320fc33cefa;
contract probe3e98dc193a66ea74585b171ee677d2b91097703244e1226966a7fa8e968d8422.

Full locked workspace, strict all-target Clippy and original terminal.py pass.
A tmpfs quota caused Os122 while profile fixtures were created; no product
assertion caused those failures. The full suite passed after moving owned
TMPDIR/logs to disk. Fresh evidence under _verification/tui374/logs:
fleet-final-workspace.log, queue-phrase-keyboard-{80,120}.log,
fleet-strict-go-live.log and fleet-terminal.log; Clippy also passes in
/tmp/sl-tui374-fleet-final-clippy.log. Successful generated fixtures require
confirmed owner close before removal. Failed generated Fleet roots remain
recorded by their controller output for later owned-state disposition. Fleet UI,
doctor, external editor process, cancellation and durable recovery remain open.

Next RECOVERY-1 / update integration increment (Core #2449): preserve the exact
accepted terminal operation when independent postcondition reads fail. A typed
postcondition error and explicit no-retry observation accompany the known root;
missing source verification does not become dispatch uncertainty or a replacement
grant. Existing mismatch assertions remain meaningful and also require root
retention. Add an explicit consuming update probe for pinned initially-v1 service:
Observer denial, fresh check/download/install-v2 grants, exact accepted receipt
reads, installed tag readback, and explicit lack of independent download-artifact
visibility. No force override, hidden runtime restart or write replay is added.

Stage-28 consuming update probe / known-root checkpoint: contract_probe updates
accepts explicit private UPDATE_TEST_ORIGIN/ADMIN_TOKEN/OBSERVER_TOKEN for service
pinned, requires installedv1, then consumes fresh check/download/install-v2 plans.
Each Observer must be authenticated for reads and receive an actual permission
refusal. Every accepted operation is followed and re-read by original root; final
installedv2 is read independently. Download artifact bytes remain explicitly not
independently verified. No force field, runtime restart or execute replay is added.
Known receipts are printed on a later probe failure, which exits nonzero.

Shared complete_receipt now retains the exact valid accepted operation when a
postcondition source read fails. postcondition_error is a closed typed observation
failure; None is not itself a verification claim. Wrong installed tags/config
state still fail observation, never receive a verified label, and now also retain
the original root. Invalid operation/result identity still fails admission.
Updated negative assertions preserve those refusals and additionally require
known-root retention/no verified source claim. An immediately terminal update
followed by503 source then a successful same-root read requires only one execute.
Full locked workspace, strict all-target Clippy and probe build pass, with disk
TMPDIR. Evidence _verification/tui374/logs/update-{root-tests,probe-workspace,
probe-clippy,probe-build}.log. Probe SHA256
c891d50b9b448f5de82475805dc81d46f966e4c61eeb9a8906b94a6c3c752eb1.
Actual Core #2449 integration is pending the backend owner's pinned harness run;
this checkpoint does not claim actual update or full #374 qualification.

Next catalog/registration probe increment (Core #2447/#2448): consume the existing
source-owned grant/preview/execute clients using explicit private fixture inputs.
Require authenticated Observer permission refusal, original accepted root reads
and independent catalog/registered-row projection. Catalog effect remains
catalog_install; released registration deliberately uses service-install-family
confirmation but service_registration operation. Do not infer runtime install or
artifact-byte verification from registration. Preserve known receipts on later
read failure, and never retry an execute. Actual update62969fc owner-run evidence
now passes against Corea5e93a69 (2449-probe4.log), separate from local tests.

Stage-29 catalog/registration probe checkpoint: contract_probe catalog-install
uses explicit CATALOG_TEST_ORIGIN/ADMIN_TOKEN/OBSERVER_TOKEN/PACKAGE. registration
uses REGISTRATION_TEST_ORIGIN/ADMIN_TOKEN/OBSERVER_TOKEN/REPO/TAG/EXPECTED_COMMIT/
EXPECTED_MANIFEST_SHA256. Both authenticate the Observer read session, require an
actual permission refusal, consume one fresh admitted plan/phrase and preserve
known root across follow and an extra original operation read. Catalog checks its
installed projection with catalog_install effect; registration checks its
registered row, explicitly does not imply runtime installation or independently
observed repository identity. Artifact bytes/runtime launch remain unverified.
Source failures retain known receipt and fail probe qualification; no execute is
retried. Closed catalog permission reason now remains distinct from generic
source-unavailable refusal, with an exact negative boundary test.

All12 catalog transport tests, strict all-target Core Clippy and example build
pass. Evidence _verification/tui374/logs/catalog-probe-{tests,clippy,build}.log;
probe SHA2567458f9cbfdb42ab83ec6c52bb20002dd375aa780a0e2208ab9051eed663ec8f4.
Actual #2447/#2448 evidence is pending owner-supplied native fixtures. Owner-run
unmodified update62969fc probe passed against Corea5e93a69b4bc86409ef6ccf3c21a137d8f7aa6ba:
three accepted original roots, explicit Observer denials and installedv2; see
_verification/rust-ga-2379/2449-probe4.log. It remains candidate evidence with
explicit download-artifact visibility limits, not installed/release qualification.

Next ADMIN-1 keyboard increment: live Stack Actions M opens a dedicated typed
runtime fleet reader. Preserve existing marked-service batch interactions and
seven workspaces. A/Z/O/U select source-owned start-all/stop-all/reload/startup
choices; startup previews the opposite of the actual published setting, never a
guessed value. Required exact Core phrase and full ordered-target review remain
before one execute. Older default sources expose only start/stop; unavailable
choices stay explicit. Restart-all composition remains pending separate two-root
custody; do not invent a runtime_restart_all endpoint or auto-execute a phase.

Stage-30 fleet keyboard checkpoint: live Stack Actions b/M opens the typed runtime
reader, preserving marked-service batches and all seven workspaces. A/Z/O/U
review source-owned start/stop/reload/actual startup toggle with exact Core phrase
and complete ordered targets. Default older sources show only two actions.
Uncertain/interrupted receipts retain the common actor/connection custody.

Actual immutable Core composition2416-af487f27 runtime-only proof passes native
80×24 and120×36: authenticated Observer refusal, wrong phrase causing no execute,
exactly five explicit previews/executes (startup true thenfalse), ordered targets,
scalar state readback, reload's explicit scalar-verification limit, empty reload
unavailability, no navigation replay and original PTY restoration. Unchanged Go
independently reads the final operation/startup and admits a fresh runtime preview.
This exercises fleet only, not Doctor or implicit hooks. Source binary SHA256
e9250a25b2c9428dc90edfbde66a9a2a6148387fd2ef853bec93ac92bf958dfe.
Full locked workspace including protected Lab, strict all-target Clippy and
original terminal.py pass. Evidence _verification/tui374/logs/fleet-keyboard-
{80,120}.log and fleet-ui-{workspace,clippy,terminal}.log. Successful owned fixture
shutdown was confirmed before removal. Restart-all two-phase custody, doctor,
external editor process, cancellation and persistent recovery remain open.

Next PROOF-1 increment: parameterized read-only Explorer fixture consumer for
installed, network, routes, security, MCP metadata and Broker references through
the existing bounded Client.records projection. Private explicit fixture origin
and header token only; print projected public records, never raw server JSON.
Backend owners supply exact fixture assertions independently. Successful reads
do not qualify listening ports, proxy health, URLs, secret values or UI adoption.

Stage-31 probe checkpoint: explorer <collection> is implemented for the six
collections above. The three existing Explorer projection tests, locked example
Clippy/build and formatting pass; logs explorer-{tests,clippy,build}.log under
_verification/tui374/logs. Actual backend fixture/reference qualification remains
pending the owning producer; no new UI or write qualification is claimed.

Next ADMIN-1 increment: standalone recovery Doctor uses the original validated
recovery grant, generic service preview exact three fields (no input), consuming
execute exact five fields, canonical service-recovery-doctor phrase and original
operation custody. Revalidate recovery grant/generation/epoch before dispatch.
Default public cancellation remains false. Observe recovery history separately;
rows lack operation identity, so do not infer correlation from timestamps or
claim doctor effects from history alone. Implicit restart hooks remain excluded.

Stage-32 standalone Doctor client checkpoint: RecoveryDoctor now admits only the
validated recovery source, preserving definition/generation/epoch/context through
preview and consuming dispatch. Exact three-field preview omits input; exact
five-field execute uses canonical phrase. Default cancellation extension is
refused. Four focused cases cover exact requests/original root, generation drift,
permission/wrong phrase and malformed effect/cancel flag. All19 lifecycle tests,
full locked workspace, strict all-target Clippy and formatting pass; see
_verification/tui374/logs/doctor-{lifecycle,workspace,clippy,build}.log.

The doctor-execute <service> generated-fixture probe follows one accepted root and
reads that root again, then separately reads recovery history. Counts are explicitly
uncorrelated with the operation and effects independently unverified. Actual
native program-count proof and UI adoption remain pending. No implicit restart
hooks or negotiated cancellation are adopted.

Next ADMIN-1 keyboard increment: live selected-service F8 menu adds o Recovery
Doctor through the same guarded lifecycle preview/phrase/receipt controller.
Preserve demo menu geometry and all existing navigation keys. Source refusal
remains explicit; no raw history row or display state grants execution. Actual
keyboard proof waits for standalone Doctor fixture admission/program evidence.

Stage-33 Doctor keyboard checkpoint: live F8/o uses the common guarded lifecycle
controller; demo menu remains unchanged. Actual immutable Core2416-af fixture
passes at80×24/120×36: Observer403 with no POST, wrong phrase with no execute,
exact3 preview/exact5 execute, one successful operation and independently counted
one doctor program invocation, no navigation replay, private-token exclusion and
PTY restoration. Successful fixture shutdown confirmed before removal. Binary
SHA256 f187e70fa64a0b52bcfe63fc971fa65bab624e8419e34e47086d04b92a26d43c.
Evidence _verification/tui374/logs/doctor-keyboard-{80,120}.log. Full locked
workspace including protected Lab, strict all-target Clippy and unchanged
terminal.py pass (doctor-ui-{workspace,clippy,terminal}.log). Default Doctor
cancellation remains false; no implicit restart/hook or history correlation claim.

Doctor review follow-up: direct TestBackend cell rows prove live Esc is the last
of15 inner menu rows at80×24/120×36, with Doctor immediately above and Esc closing
without a request. Demo hides the entry and a literal o key queues no command,
showing Offline demo instead. Focused doctor-menu test passes; source product
behavior unchanged from Stage33. Independent backend owner also ran immutable
e0305ec consuming probe successfully, matching exact operation to committed claim
and program count1; log /tmp/sl-2416-consuming-client.log, Core2c6067b8.

Next ADMIN-1 restart composition increment: W remembers operator sequence intent
and first reviews Stop all. Only a succeeded, settled Stop all with independently
verified stopped inventory and an additional original-root read may offer Enter
for a fresh Start all preview. Require original actor/workspace/client context
through that transition. Start gets its own fresh grant, complete target review,
phrase and operation; never execute or resume a phase automatically. Declining
after Stop all leaves an explicitly partial sequence. Preserve both root IDs;
uncertainty never advances. No runtime_restart_all endpoint is invented.

Stage-34 restart sequence checkpoint: Fleet W reviews Stop all first. A succeeded,
verified stop offers Enter for a fresh Start all preview; the client rereads that
exact stop root, checks original context and fresh source, and still requires a
separate phrase/execute. Both roots stay visible through the sequence. Unknown
result, unavailable verification and changed actor tests refuse advancement.

Actual immutable Core2416-af native80×24/120×36 proofs pass: initial Start,
separate Stop/Start roots and phrases, original stop-root GET, wrong phrases with
no execute, idle with no phase advance, and a second stopped sequence declined
without resuming. A separate final complete inventory independently confirms
api/db remain stopped. Each run has exactly4 previews/executes including setup and
the declined sequence's Stop. PTY restored and owned shutdown confirmed. Binary
SHA256 f0dacb9c30d83530c13e68252f8a618bb23f376c7f4df6d198b8ad4e956eeabd;
logs restart-keyboard-{80,120}.log. Full locked workspace/protectedLab, strict
all-target Clippy and unchanged terminal.py pass (restart-{workspace,clippy,terminal}.log).
No new backend action, automatic phase execute or resume is introduced.

Next CONFIG-1 external process increment: match unchanged Go literal EDITOR
argument parsing without expansion or shell, resolve executable before entering
the private temporary directory, pass only the existing environment allowlist,
and keep credentials/forms out of diagnostics. Create the bounded public-scalar
projection only when the terminal is suspended for actual execution. Refuse
symlinks/nonregular/oversized output, stage validated changes without preview or
write, then use original source-bound fresh admission for any later preview.
Restore terminal modes and redraw on success/failure; cleanup only owned files.

Stage-35 preparatory editor checkpoint: test-only staged external_editor module
ports the literal argv parser and exact environment-name allowlist, resolving an
absolute executable before changing directory. Three focused tests cover quoted
spaces, literal shell tokens, empty/unfinished input, absolute executable and
allowlist exclusion. Unchanged Go literal/Windows-POSIX argument tests and strict
workspace all-target Clippy pass; logs editor-argv-{tests,go,clippy}.log.
This module is not wired into product builds yet: temporary-file process/TTY
execution and actual editor lifecycle proof remain pending. No new editor flow
or config write is qualified by this preparatory checkpoint.

Stage-36 external editor process checkpoint: live public scalar editor E resolves
a literal executable/argv before running, suspends owned terminal modes, creates
a private0700 workspace/0600 projection only for actual execution, and restores
terminal/redraw afterward. Unix holds the directory and opens a fixed leaf with
openat/nofollow/nonblock; Windows opens reparse points without following and
refuses reparse metadata. Reads check regular-file/size and remain bounded to65536 bytes; Unix also
compares the opened leaf identity with its nofollow metadata. Only the unchanged Go environment allowlist crosses into the child.
Unix execve explicitly avoids execvp's implicit invalid-image shell fallback;
Windows batch targets are refused instead of inserting cmd. Ctrl+C interrupts the
direct editor while parent cleanup custody survives, then prior handler is restored.

Validated output is staged against the original ConfigForm only. No preview or
write follows save automatically; existing fresh source/actor admission remains
necessary for a later explicit preview. Spawn error, nonzero exit, invalid YAML,
symlink/oversized output or interruption preserve prior staged edits and issue no
mutation request. All messages stay closed; projection/form/credential values are
not diagnostics. Owned projection cleanup is verified before accepting the result.

Actual generated Rust editor plus Core2411 keyboard proofs pass at80×24/120×36:
invalid executable (no shell fallback), nonzero edited-file exit, oversized output,
unknown schema, symlink to untouched canary, real controlling-PTY Ctrl+C with child
exit observed via pidfd and parent signal disposition restored, and successful
atomic rename/save. Every failure has zero POST and zero new staged edits; success
remains staged until separate preview/phrase/execute, then native scalar readback
and prepared-catalog content verify monitoring.enabled=true. Source unchanged.
All projection roots removed, original PTY restored and Core shutdown confirmed.
Binary SHA256 cacc6fb8786cbf6c1a7840dc0eb94d709b342868b058e505a7b49fcda294c086.
Logs editor-keyboard-{80,120}.log, editor-workspace.log, editor-process-clippy.log
and editor-terminal.log prove full locked workspace/protectedLab, strict Clippy
and original terminal.py. Native editor runtime proof is Linux only. Full Windows
cross-check stopped for absent x86_64-w64-mingw32-gcc; an isolated exact process
module (without Core-coupled Request) passed strict Windows GNU Clippy/type-check
using the same locked direct dependencies, editor-windows-module.log. This does
not substitute for full Windows CI or runtime qualification.

Next RECOVERY-1 cancellation increment: only an advertised active original
service operation can open cancellation review. Re-read the exact root and its
actor/workspace context before review and again immediately before a single
explicitly confirmed POST /operations/{root}/cancel with exact empty object.
Share an attempted flag across receipt clones/polls so possible dispatch cannot
be retried. Preserve the original operation after malformed/lost cancel replies;
requested/unsupported/too_late are acknowledgements, never terminal completion.
Doctor/config/reload/removal default false flags stay unavailable. No automatic
cancellation, replacement root, execute retry or connection fallback is allowed.

Editor distinct-review correction: keep Interrupt at run function scope before
Workspace::new until cleanup and all local drops, protecting mkdir/projection
creation and readback/cleanup as well as the child. If held-directory open fails
after mkdir, remove only that new empty directory before returning. Injected
open-failure test proves removal; seven focused editor tests and strict Clippy
pass. Repeated actual seven-mode PTY80/120 including Ctrl+C, no-apply failures,
private cleanup and confirmed save pass, plus original terminal.py and strict
Windows standalone-module Clippy. Logs editor-cleanup-{tests,clippy,keyboard-80,
keyboard-120,terminal,windows-module}.log. Corrected binary SHA256
0286e5dbaf39232d158234acd742890d67c8d4e125c88e8ae96d21b480a419da.

Stage-37 cancellation checkpoint: active advertised service receipts expose C
review and explicit y request, with Esc declining before POST. Review and confirm
each re-read the exact original root/context; confirm performs one additional
context check, then POSTs exact {}. A clone-shared attempted flag fences any
second POST after possible dispatch. Lost/malformed acknowledgement preserves
the known root, publishes closed uncertainty and permits only original-root
follow. Requested/unsupported/too_late never fabricate terminal completion.
Original scope/context/correlation remain checked through polling. Existing Go
forbidden cancellation flags on synchronous lifecycle/install/registration now
fail closed in the Rust operation codec too. Doctor remains default false.
Background polling pauses during cancellation review to avoid swallowing the
explicit confirmation key; confirm still fetches fresh eligibility and context.

Eight acknowledgement/error cases, six pre-POST actor/root/eligibility failures,
clone ticket fencing, and synchronous-flag regressions pass; unchanged Go
TestOperatorCancellationRetainsOriginalContextAndOwnOperation passes. Actual
immutable #2413/#2340 consuming action probe reaches cancelled, rereads original
root, and fences another attempt; its process teardown field stays unverified.
Actual native action keyboard80×24/120×36 normal and lost-reply cases pass: one
execute, one cancel, declined review no POST, original-root GET after cancellation,
two independently held live process pidfds drained, no repeated cancel/navigation
replay and PTY restoration. Failed cancel error canary never appears. Binary
SHA256 d2745118b3c74773b17df00afde569440746b657c1ff5d254ed6600940d0bedf.
Full locked workspace/protectedLab, strict all-target Clippy and original
terminal.py pass. Logs cancellation-{tests,workspace,clippy,terminal,go,client}.log
and cancellation-keyboard-{80,80-lost,120,120-lost}.log. This is same-session
attempt custody, not durable server cancellation idempotency or restart authority.

Setup cancellation actual proof remains unavailable on the historical composed
Core: a long setup execute blocks before returning any accepted root, so the
client correctly retains unknown submission without retry. Core #2469 owns that
async-root gap; no frontend relaxation or inferred root is used. Failed generated
roots are retained. Independent post-check of both recorded helper processes in
all3 failed setup roots found no live process; this does not turn unconfirmed
gateway shutdown into a pass. Parent is preparing the corrected composition.
Persistent recovery and complete remaining native collection/UI qualification
remain open; #374 is not ready for PR/closure yet.

Parent-supplied #2469 setup consumption follow-up: exact immutable d2745118 TUI
passed all4 setup cancellation keyboard cases (80/120, normal/lost reply), one
execute/one cancel, same root and two held PIDFDs drained. Evidence
_verification/rust-ga-2379/2469-pty.log and2469-pty2.log. This closes the historical
fixture protocol gap for that disposable candidate only; integrated host proof
remains outstanding. Separate bounded #2469 review found sticky unknown-start
state needed; parent owns the correction and compatibility gates.

Next RECOVERY-1 retained-record increment: preserve the existing platform config
path service-lasso-tui/operation-reconciliation.json, compatible metadata-only V3
and current native arbitration. Preserve V2 original bytes; never clear/migrate
unsupported or mismatched records. First add closed V2/V3 codec and read-only
exact-root reconciliation; no filesystem writes/clears until identity, same-file
exclusion, existing custody/publication journal and CAS outcomes are qualified.
No credentials, phrases, request bodies or idempotency keys enter saved metadata.
Unknown execution without an accepted root is not reconstructed from lists/time.

Stage-38 metadata-only retained codec: closed V2/V3 decoding matches 128 actual
unchanged-Go observations (46 accepted), including scope presence, all admitted
actions, normalized numeric versions, duplicate/unknown members and byte bounds.
Accepted records retain exact original bytes; Debug and public errors hide record
contents. Focused retained tests and strict workspace/all-target Clippy pass.
No file access, restoration request, migration, publication or clearing is added.
The independent #2469 sticky-quarantine correction review passed exact3c37288b;
compatibility and integrated-host qualification remain separate gates.

Stage-38 review correction: raw serde diagnostic text is retained only inside a
private cause wrapper; every public Display/Debug/error-chain layer is static.
A sentinel unknown-member/value regression walks the complete source chain.
Three retained tests and strict workspace/all-target Clippy pass.

Stage-39 read-only retained-root reconciliation: Client.saved_operation admits
only decoded V3 and reads exactly that original escaped operation ID, under
matching context checks before and after. Existing closed service/runtime DTOs
validate root/action/scope/service/results. Returned observation exposes only
root status metadata and settled state, with no receipt/execute/cancel/clear
authority or recovered private-intent postcondition claim. V2 and dot path
segments refuse before HTTP; original saved bytes remain unchanged. Four
loopback suites cover both scopes and interrupted/unknown/running states, actor
changes on either side, mismatched identities/results and escaped IDs. Focused
tests and strict workspace/all-target Clippy pass. Local storage, follow-state
monotonicity, UI restoration and actual native restart proof remain pending.

Stage-40 read-only follow custody: immutable observations retain endpoint/context,
correlation and creation identity, last update and terminal outcome. Follow
refuses changed saved scope/action/service/root/context/endpoint before HTTP,
and rejects changed root identity, backward updates or terminal outcome after
read. Unknown/interrupted stay unsettled; settled state is not clear authority
or proof of private intent, runtime target roster or autostart choice. Six read
suites plus three codec suites and strict workspace/all-target Clippy pass.
Storage/publication/cleanup and UI/native restart remain pending.

Stage-41 additional actual native qualification: immutable873 catalog consuming
probe passes #2447 fixed-ZIP install, v1 catalog/owned-file postconditions and
original-root restart read. Native d274 UI passes Observer/wrong-phrase/single
execute and catalog version readback at80/120, no navigation replay and PTY
restoration. Immediate terminal acceptance needs no extra UI root GET; the
independent fixture reads that exact root after Core restart. Immutablede74
Broker reader and native d274 Broker keyboard pass populated-reference initial,
reopen and actual Broker restart at80/120, exact full rendered wrapped reference
and present state, with Observer403/unavailable503 source fences. Metadata only,
no secret delivery/effect qualification. Node22, separate disk TMPDIRs, preserved
original recipes and copied keyboard adaptations are bound in
evidence/374/native-collections.json. Test-only label/wrapping failures and owned
failed fixture roots remain retained. Broader host matrix and remaining native
collection/UI slices remain open; persistence is still not implemented.

Stage-42 native Installed/Security/MCP qualification: immutablede74 consumes
Installed after catalog install with installed yes, stopped/running no and no
external-artifact version; native d274 Installed keyboard80/120 verifies the
actual row. Frozen Core251c2343 metadata fixture independently passes unchanged
Go + immutablede74 readers for Security32/MCP1,26,44 across disabled/read-only/
guarded profiles. Native d274 Security/MCP UI80/120 passes all3 profiles, complete
rendered counts, no mutation methods, PTY restoration and protected-state hashes
unchanged. Full auth/browser/no-store/cursor/expiry assertions are retained.
Security differential is Admin32; native Observer effective workspace-read1 is
preserved. MCP describes enabled native classifiers only, not full capability
parity or SSO/bootstrap/host readiness. Pins/copies/logs are in the existing
native-collections receipt (filename evidence/374/native-collections.json).
Installed state-label test failure remains retained; no product relaxation.
Persistent storage, remaining UI slices and integrated/supported host matrix
remain open; #374 is not ready for PR/closure.

Stage-43 native release UI and remaining Explorer qualification: immutable d274
registration80/120 proves exact four-field input, reference-compatible Observer
unavailable grant with no POST, wrong phrase refusal, one accepted original root,
registered-row readback and no runtime install implication. Independent fixture
restarts and reads the exact root/manifest. Updates80/120 proves fresh check/
download/install plans, three distinct accepted roots, wrong-phrase guards,
explicit download limitation and exact installed v2. Immediate terminal responses
need no extra UI root GET (sameRootReads=false); independent fixture retains
all3 original-root reads and v2 restart checks. No navigation replay, terminal
restoration, fixed generated transports only; no current publisher readiness.
Network/Routes keyboard80/120 independently consumes 30 rows each; Network's
31st Host traffic row is separate from allocation metadata. Allocated/active
rendering, no UI mutation methods, unchanged launch count and owner/source/actor
fences pass. Direct hook reports referenceCases0/no Go rerun; prior evidence
stays separate. No listener/proxy-health/general-resolver/effects inference.
Test assumption failures and cleanup disposition are in native-releases.json
and native-collections.json. All six requested Explorer collections now have
scoped actual typed/native UI evidence. Persistence and integrated/supported-host
matrix remain pending; #374 has no PR/closure claim.

Stage-44 Graph input parity: unchanged Go operatorMetadataPatchInput admits the
exact automatic spelling for an explicit nullable position reset. Rust now
stages that same reset while preserving existing null and Clear controls. The
actual refusal is retained in metadata-automatic-red.log; unchanged Go parser
test passes in metadata-automatic-go.log, all98 TUI unit tests/protected Lab
and strict workspace/all-target Clippy pass. A bare decoded test source remains
unbound and cannot produce a preview; early test assumptions about that source
were corrected without relaxing SDK identity admission (retained failure logs).
Existing actual metadata null-reset CAS route proof remains separate; no new
backend or integrated-host qualification is claimed for this spelling change.

Stage-45 private custody format only: opaque SavedCustody decodes the existing
two65536-byte SLARC001 slots with SHA256/reserved/padding checks, consecutive
generations, no torn nonempty-slot fallback and ready-only admission. Full native
uint64/int64 facts use raw integer spelling and actual parse causes privately;
public safe-number/floating JSON is not reused. Original bytes remain exact and
all chained diagnostics are static/private. Ninety-nine actual unchanged-Go
loader observations (21 accepted,3 unresolved) match Rust, including full-width
integers, signed/unsigned negative zero, required closed fields, native facts,
base64/null bounds, private observations and preimage agreement. The reference
injects synthetic owner facts into owned temporary regular files: this is format
proof, not native handle identity, exclusion, close/release or publication proof.
Focused custody, full locked workspace and strict all-target Clippy pass; logs
custody-{go,tests,workspace,clippy}.log. Existing SHA256/base64 libraries implement
the established format. No user-config access, filesystem persistence, migration
or clearing is wired; ready metadata alone never proves last native release.

Stage-46 original native owner primitive: actual Linux original parent and
persistent same-file exclusion, no-follow/regular/private owner checks, frozen
read buffers and actual file/parent identity matching are now qualified against
owned fixtures and the unchanged Go native reader. Five actual suites plus the
subprocess driver cover held exclusion/positive release, symlink/nonregular
refusal, ready-but-wrong-native facts, five injected close/retarget modes, and
new-read observation isolation. Original File objects/error objects/facts stay
private and process-resident after unconfirmed close; retired/reused descriptors
are never retried. Acquired-lock flags never imply successful final release.
Actual Go is blocked while Rust owns, then reads after release; original V2
bytes remain exact. Full locked workspace and strict all-target Clippy pass.
This primitive may create the established empty custody file in its explicit
owned directory; it has no operation-record pathname IO/publication/clear API.
It does not yet validate publication/recovery markers or provide record CAS,
journal/rollback or UI recovery. Windows owner and MacOS/integrated host proof
remain pending. Pins, limits, initial unqualified harness/log limitation and
retained fixture disposition are in evidence/374/native-owner.json.

Stage-47 necessary write-file safety: actual single-link and exact0600/no-special
permission bits are checked under original native exclusion and rechecked after
acquisition; this remains a fact check, not transaction/publication authority.
Unchanged Go admits nlink aliases and setuid/setgid/sticky; owned comparison
observes its hardlink alias change during private close. Rust refusal leaves
bytes/mode and all operation-record bytes unchanged. Go setuid close is
unconfirmed, explicitly retained as such; all reference outcomes remain in the
owned fixture. Original per-file allocations are stable boxed objects and
per-handle close result reuses the exact private cause object without retry.
Full locked workspace and strict all-target Clippy pass. Pins, reference results
and stricter-refusal rationale are in evidence/374/native-write-file.json.
Actual record transaction/read/write/marker/CAS/UI recovery and host gates remain
open; no publication or clear claim is made.

Stage-48 native read-only inspection: original lock owner now admits the closed
V2/V3 record through bounded no-follow native reads and fresh named identity,
ready-journal/preimage checks. Existing publication and recovery markers are
preserved and refused before target IO. Missing record and separate actual read
buffers/causes remain private. Actual unchanged-Go exclusion/release interop,
closed codec corpus through files and negative native fixtures pass. No journal
advance, migration, clear or UI adoption. Evidence: native-record-read.json.

Stage-49 private preparation only: strict fresh target preimage, UID, single link
and exact mode checks precede exclusive publication-marker creation and native
journal preparation. Each private slot write/sync/readback rechecks custody and
marker identities; actual buffers, confirmed counts and original failures are
retained. Explicit no-apply settlement writes settled/ready phases and removes
only the original marker identity before final owner close. Drop, crash, native
write refusal/partial write and replaced/aliased/special target/custody retain
exclusion and recovery evidence; actual unchanged Go cannot admit them. Both
present and absent records survive byte-for-byte and unchanged Go reads after
positive settlement/release. This type has no apply/clear API. Product replacement,
clear, rollback, UI persistence and supported-host integration remain pending.
Evidence: native-preparation.json. No production adoption or platform claim.

Stage-50 native replacement primitive: explicit publication retains verified
original backup, replacement and compatible recovery marker under the original
exclusions. Absent install uses no-replace; present install swaps held entries
and verifies both versions before confirming the replacement and directory
sync. Private writes/readbacks retain their actual original file context,
requested bytes and confirmed prefix. Effect evidence distinguishes unchanged,
replacement applied and unresolved even when final cleanup fails. Exact verified
rollback after an injected publication-sync failure restores the original;
its error deliberately retains custody/evidence rather than claiming release.
Known applied replacement plus failed settlement stays applied with a warning,
never an inferred restoration or automatic clear. Once-only results prevent
another attempt. Actual generated Linux/unchanged-Go V3 reader proof passes for
present/absent plus stale/alias/special refusal; actual death after swap keeps both
versions and blocks a new reader. Seven injected boundaries, unexpected-target
no-replace and observed noncooperating namespace interference are retained as
negative evidence, not a generic namespace CAS claim. Source primitive does not
supply accepted-root semantics, migration authority or UI arbitration. Clear,
UI persistence/recovery, MacOS/Windows/integrated host proof remain open.
Evidence: native-replacement.json; prior stage scopes remain historical.

Stage-51 explicit native clear: exact expected existing bytes and strict held
file facts precede a private original copy/recovery marker and no-replace move
of the original entry to its recorded capture name. The existing private
preparedName field identifies that capture for clear; default Go clear emits an
empty field, but unfinished markers remain refused by both readers. No new wire
field or automatic recovery interpretation is introduced. Known absence and
parent durability precede ClearApplied; positive settlement removes only exact
held private artifacts. Restore uses no-replace and cannot overwrite an appeared
record. Unexpected captured data, interrupted clear, applied/cleanup failure and
failed restore retain evidence and original exclusions. Shared rollback handling
now retains both initial and rollback failures, and replacement rollback checks
the displaced object before declaring restoration. Actual Linux V2/V3 clear and
unchanged-Go absence readback pass; duplicate clear is cached, original bytes stay
in custody, and stale/replaced/alias/special inputs refuse. Actual killed owner
post-capture keeps two original copies and refuses automatic completion. This
primitive is not semantic root-cleanup authority; unknown/interrupted and runtime
roster/autostart postconditions remain requirements for future UI wiring. No UI
persistence/adoption or supported-host qualification. Evidence: native-clear.json.

Stage-52 receipt metadata projection: accepted lifecycle, restore, guarded Queue
and runtime receipts can emit closed V3 metadata using their immutable actual
root/context. Exact scope excludes service identity for runtime, and all private
endpoint, request/plan, correlation, postcondition intent, roster and autostart
choice stay out. No HTTP request or storage side effect occurs. Same-owner checks
compare decoded identity/context but preserve original byte spelling and refuse
cross-V2/V3 equivalence; they confer no cleanup or migration grant. Three focused
suites cover all sixteen service actions and five runtime choices, private
sentinels, numeric spelling, changed roots/actions/services/actors and legacy
separation. Locked workspace, strict all-target Clippy and fmt pass. This is SDK
projection only; UI durability and recovered semantic postconditions remain open.

Stage-53 read-only legacy recovery: exact connection name and canonical unchanged
Go context digest bracket an exact own-ID read. The existing closed service or
runtime root decoder validates authoritative action/scope/service/result before
emitting a V3 migration proposal and readonly observation. No file write, list
lookup, submission, cancellation or clear occurs; only a later current UI epoch
with exact original-byte custody can publish it. Generic V3 read still refuses
V2 implicitly. Eleven synthetic context cases match actual unchanged-Go digest,
including invalid binding refusals. Four new loopback suites prove service and
runtime proposal/follow, no-request wrong profile, wrong/rotated context, foreign
root/action/scope refusal, byte preservation and unknown/interrupted unsettled.
Existing V3 immutable-root tests remain green. Locked workspace, strict all-target
Clippy and fmt pass. No real native legacy UI adoption or cleanup claim yet.

Stage-54 automatic cleanup permits remain separate from local file mutation.
A fresh exact-root read plus original live receipt intent may issue a ten-second
nonconstructible permit. Retirement immediately invalidates it; restored readonly
observations cannot be passed to the live-receipt API. Runtime uses the unchanged
accepted target roster and original autostart choice, scalar/config restore/Queue
paths require their typed postcondition. Authoritative successful command,
doctor, download and runtime reload permit retirement without claiming independent
external effects. Unknown/interrupted/failed/cancelled and mismatched/unavailable
postconditions issue no automatic permit. Nothing is automatically cleared or
UI-wired yet. Three runtime suites cover four original/actual autostart choices,
eight roster/state combinations and changed root/actor; consuming config verifies
scalar match/mismatch, two state/lifetime suites cover outcomes/expiry/retirement,
and a compile-fail case excludes recovered metadata. Locked workspace, strict
all-target Clippy and fmt pass. Evidence: cleanup-permits.json. Reviewed local
retirement, durable UI arbitration and actual native flows remain open.

Stage-55 reviewed local retirement is distinct from automatic cleanup. Resolved
V3 metadata can enter a one-minute readonly review, show an exact local phrase,
and after correct response perform another fresh immutable-root/context read.
The resulting ten-second permit has ReviewedLocalRetirement basis, no inferred
private postcondition, and no backend execution/cancel/replay capability. Wrong
phrase or retired/stale context/root denies; unknown/interrupted never enters
review. Service/runtime succeeded/failed/cancelled cases pass with exact GET-only
harness assertions and unchanged bytes; three new suites cover wrong response,
retirement, unknown/interrupted and confirmation-time actor/correlation drift.
Lifetime checks reject expired review/permit. Full locked workspace, strict
all-target Clippy/fmt pass. No filesystem clearing or UI wiring occurs from this
SDK stage. Evidence: reviewed-retirement.json. Actual guarded clear must recheck
metadata_if_fresh and exact current bytes under original exclusions.

Stage-55 correction: review now requires the exact original local watch channel,
not merely identical endpoint/Core context. Both original one-minute lifetime and
session state are rechecked after the blocking follow, before creating a permit.
A second active same-endpoint client cannot take over; an actual two-second
response delay crossing the original deadline denies a new permit. No test-only
expiry controls remain. Full locked workspace and strict Clippy/fmt pass on this
correction independently of preserved native-guard WIP. Evidence appended to
reviewed-retirement.json; no storage/UI adoption claim changes.

Stage-56 guarded native clear consumes and retains the actual typed permit.
Decoded owner equality and metadata_if_fresh are checked under original custody
at entry and again at the final capture boundary after staging. A retirement at
that boundary refuses product mutation, preserving the original record, private
recovery marker, actual permit/input allocation and native owner. Check facts
record absence of freshness separately from a false owner comparison. Repeated
failure returns the same cached result without replacing its permit or retrying;
a completed no-apply transaction is never relabelled ClearApplied. Two Linux
native suites cover valid clear, wrong actor, already-retired, retirement during
staging, cached refusal and truthful no-apply result; higher SDK issuance remains
separately qualified. Full workspace, strict Clippy/fmt pass. No UI clearing is
wired yet. The caller must also precheck freshness before preparation. Evidence:
guarded-clear.json; actual negative fixture paths are retained in its log.

Stage-57 production UI custody wiring (bounded Linux checkpoint): one shared
metadata store survives connection epochs. Execute retains the original native
exclusions across the backend call and consumes that same owner into publication.
Accepted roots remain visible if a noncooperating writer prevents publication;
foreign bytes and native failure evidence remain retained and further writes stop.
Live typed evidence reaches only guarded clear, with pre-staging freshness check.
F5 cannot recreate retired metadata. Reopened V3 roots support metadata-only F5,
then resolved-only typed local retirement; unknown-after-crash remains saved.

Observed production executable/PTys at 80x24 and120x36: publish→exit→reopen→read→
explicit local retirement, unknown retention, accepted-root/foreign-file conflict
and simultaneous second-client denial while execute awaits its reply. Ordinary
configure/reload and OAuth/profile/TLS sessions pass. Actual generated native Core
scalar config journeys at both sizes bind the ready-to-release/clear-applied
journal original to the exact accepted Core root; scalar readback and original
source preservation remain asserted. These fixture bins are the earlier private
#2411 composition, identified by hashes, not current develop/host qualification.

Pending: production V2 migration UI, interrupted dispatch without a known root
(durable replay capability is deliberately absent), missing config-base creation,
Windows native custody, macOS/Windows observed host matrices and integrated Core
journeys for the wider mutation roster. No complete #374/Go-removal claim. Evidence
manifest: ui-custody.json. Owned test config roots are isolated from user config;
negative roots and initial failed build observations remain retained.

Stage-58 review correction: local-retirement success now requires the explicit
Confirmed outcome from guarded native ClearApplied and positive release. A fresh
empty store is not evidence that this UI cleared it. Actual old executable red
proof showed the false-success message after an external deletion between review
and submit; corrected PTYs80/120 report unconfirmed with zero backend POSTs and
unchanged empty journal. The eight prior durability/positive/concurrency cases
still pass. Evidence retirement-outcome.json. Separate V2 wiring remains pending.

Stage-59 production V2 migration UI: worker returns a typed read/proposal only;
current reducer epoch owns exact-byte V2→V3 publication. Stale prior epoch leaves
V2 and journal untouched. Default, configured named-profile and explicit
interactive identities are exercised at80/120; wrong name/context preserve V2
without an own-root GET, changed original preserves foreign bytes. Twelve native
PTY cases make zero backend POSTs; migration retains metadata until a separate
resolved local-retirement review. V3 durability/concurrency/disappearance and
profile/TLS proofs remain green. Evidence ui-legacy-migration.json. Missing config
base, Windows custody, observed host matrices and broader integrated Core roster
remain open; no full #374/Go-removal claim.

Stage-60 legacy callback fence: only the matching in-flight read epoch may finish
its state. Real SDK9GET reducer regression exercises stale proposal/auth failure
against newer busy normal and legacy commands; busy/errors/current session stay
unchanged. Its own obsolete read drains safely and the fresh current read still
migrates. Twelve legacy PTYs, disappearance2, ordinary terminal and full locked
workspace/Clippy/fmt pass. The same immutable production UI also passes actual
combined Core b20b66ea scalar journeys80/120: all five Core checksums verified,
exact accepted root in clear-applied/ready journal, authoritative scalar readback,
source preservation and owner shutdown. This adds one integrated fixture journey,
not broader mutation/host or release qualification. Evidence ui-legacy-ticket.json.

Stage-61 first live startup now explicitly bootstraps missing configuration
ancestors through retained no-follow native handles. Created components require
0700/current UID and sync; existing components are never repaired. Ordinary
record/owner entrypoints remain final-component-only and later refresh cannot
recreate a vanished ancestor. Eight production PTYs80/120 cover nested creation,
symlink/regular-file refusal, and demo/help/version no-write; twelve legacy cases
and full locked workspace/Clippy/fmt pass. Actual combined Core b20b66ea scalar
UI journeys also pass80/120 with a missing owned config base, exact accepted root
in clear-applied journal and authoritative scalar/source readback. Evidence
ui-first-run.json preserves old executable red and corrected invalid demo-harness
observation. Windows custody, observed host matrices and wider roster remain open.

Stage-62 Windows native owner is staged behind a separate API: original relative
NtCreateFile directory chain, no reparse traversal, exclusive final parent and
persistent custody, private creation ACL, NTFS/write-through prerequisites,
bounded frozen journal read and cached once-only release. Genuine call/status/
UTF16/security buffers and original file objects remain retained on uncertainty;
Windows journal identity and exclusionIdentity match its persistent file per Go.
Full locked Windows GNU workspace check, strict all-target Clippy and linked
build pass using a private extracted MinGW toolchain; Linux workspace/Clippy pass.
Native Windows child/exclusion/reparse/controlled-close tests compile but have
not executed. Windows UI writes remain unavailable until the full backend/host
gates. Linux lost execute-ack PTYs80/120 additionally prove live exclusions,
second-client refusal and no invented root/private request persistence. Evidence
windows-owner.json preserves initial cross-check/lint failures. No Windows native
qualification, Go removal or completed #374 claim.

Stage-63 Windows saved record inspection is staged behind WindowsSavedRecord:
original parent-relative no-reparse open, bounded actual buffer retained on error,
frozen named/held identity and journal preimage, exact closed V2/V3 bytes, marker
refusal and preserved primary/cleanup diagnostics. No publication/clear or UI
write authority is added. Full Rust1.101 Windows GNU strict Clippy passes; reader
tests await actual Windows host execution. Hosted e497 Windows already executed
all native owner tests successfully, but its whole job failed unrelated HTTP
fixtures inheriting nonblocking sockets (fixed separately at254c90d8). Evidence
windows-record-read.json preserves that distinction and exact logs.

Stage-64 corrects a live update-download retirement mismatch discovered by the
combined b20 keyboard journey: download has reference input{}; candidateId belongs
to install, so requiring it for download kept successful metadata pending forever.
A fresh successful same-root live receipt now issues the specified authoritative
permit, retaining all session/context/outcome checks and the explicit lack of
independent artifact verification. Red typed regression and actual80-column UI
block are retained; green23 lifecycle tests and80/120 complete check/download/
install journeys prove3 distinct accepted roots and installed v2. Metadata-only
restoration and failed/unknown/interrupted cleanup rules are unchanged. Evidence
download-custody.json binds executable, combined Core, archived helper receipt
and red/green logs; this is Linux fixture proof, not complete host qualification.

Stage-65 adds dormant Windows absent-slot admission under the exact original
reader exclusions. Fresh parent/custody binding, original journal bytes, marker
absence and final metadata absence are rechecked; custody hardlinks/read-only
attributes refuse write admission. No marker, journal, metadata or backend effect
is produced. Native tests cover held exclusion, foreign later names and aliases;
full Windows GNU strict Clippy passes but native admission awaits hosted proof.
Evidence windows-write-admission.json keeps Windows UI writes unavailable.

Combined b20 fixture evidence is consolidated in combined-b20-keyboard.json:
removal, history, selected actions/setup, Fleet, Doctor, Inbox, Queue, Catalog and
registration at80/120 plus reload80; updates80/120 pin the separate cf75b790 fix.
Exact a8 UI, archived helper receipts and read-only parent Core product copies
remain explicit. Controller shutdown, unchanged-Go checks where actually run,
previous-reader restore and independent effect distinctions are preserved. The
owned helper target was removed after freezing/verifying copies. This is generated
Linux proof, not a claim that every journey ran on current TUI or every host.

Stage-66 stages dormant Windows prepare/no-apply settlement: exact original
reader/metadata preconditions, create-only marker, alternating checksummed journal
slots with native writes/sync/readback, original-object marker deletion, verified
absence and ReadyToRelease before release. Dirty drop and failures retain original
owners, native delete arguments and actual write/readback buffers; no automatic
completion or metadata publication/clear is added. Native tests for absent/V2/V3,
closed/stale preconditions, dirty owner retention and actual partial native write
are compiled/linked only. Staged tests observe share0 custody through its held
handle or after positive release. Windows GNU strict Clippy/test linking and Linux
workspace tests/Clippy pass; hosted Windows execution remains mandatory. Evidence
windows-preparation.json preserves limits and initial environment/lint failures.

Stage-67 consolidates actual combined b20 Network/Routes, Security/MCP and populated
Broker keyboard proofs at80/120 in combined-b20-collections.json. It pins a8 UI,
exact product/helper hashes and the original qualified Broker seeding controller.
Every metadata read/denial window preserves protected bytes; explicit browser
login POSTs separately change only generation and accepted login_audit counts.
The stale whole-test hash assertion and missing inventory seeding failures remain
retained, not masked. Counts and projection/effect/host limits stay explicit.

Stage-68 fixes F5 for retained metadata beside a settled in-session receipt. User
choice enters the same fresh metadata-only view offered after reopen and drops
private continuation/batch state without losing native custody. Failed resolved
roots still need exact reviewed local retirement; unknown/interrupted stay in
tracking and retain bytes. Six80/120 mock-server PTYs and actual combined failed
command/setup journeys prove no restart, no extra execute and positive guarded
clear; new explicit preview is possible afterward while Enter cannot resume old
intent. Existing durable/legacy/disappearance, workspace and cross-Clippy gates
pass. Evidence live-retirement.json preserves executable red and wrapped native
root-phrase fixture corrections. Native Windows adoption remains outstanding.

Stage-69 wires configure/reload PTYs into macOS Rust Stack using an explicitly
generated canonical private HOME and private Library/Application Support base.
It preserves Linux XDG semantics and supplied no-follow refusal paths. Linux
regression and a Linux-only fixture-layout branch exercise pass; neither is a
macOS native claim. Exact confirmation, fresh source checks, duplicate-effect
refusal, canaries and real termios restore remain unchanged. Evidence
macos-pty-fixture.json keeps actual hosted macOS execution pending.

Stage-70 stages only originally-absent Windows application through a genuine
FileRenameInformationEx call with replacement disabled. A create-only private
temporary denies delete sharing, retains its original parent tuple, and writes/
syncs/reads back through original handles and actual retained buffers. Fresh
absence and post-rename identity/body checks bracket the one native call; outcome
is cached. Native tests compile/link success, late collision preservation, actual
success followed by reported ambiguity, and existing-name refusal with no-apply
settlement. Genuine status/IO/aligned UTF16 buffers remain retained on uncertainty.
Application deliberately leaves marker/prepared journal and owner held; applied
settlement, existing replacement, clear and UI adoption remain separate. Strict
Windows GNU and Linux Clippy/fmt pass, not native execution. Evidence
windows-absent-publication.json records ABI sources and limits.

Stage-71 stages explicit applied settlement after positively observed Windows
absent-name application. Current original-handle body/identity is revalidated;
settled/ReadyToRelease journal the replacement_applied effect, original marker
deletion and absence precede final release, and repeated outcomes stay cached.
No-apply settlement cannot misreport an applied state. Tests compile/link exact
V3 reopen and3-generation/no-residue success, unapplied refusal and actual custody
close plus controlled ambiguity with original parent/buffers retained and one
close attempt. Full Windows GNU strict Clippy/fmt and test linking pass; native
execution remains outstanding. Evidence windows-applied-settlement.json keeps
existing replacement, clear, UI adoption and semantic authority separate.

Stage-72 stages existing Windows original-object capture only. Reader handles
deny write/delete sharing (stricter than Go) while live; exact named/held body
preconditions precede native no-replace rename to a fresh private name. Pinned
bytes/identity and original-name absence are verified, results cached, and dirty
owners/status/IO retained on uncertainty. Captured state refuses both settlement
forms until separately resolved. Native tests for exact V2 bytes, sharing, late
collision and reported ambiguity compile/link with strict Windows GNU Clippy/fmt;
they have not executed. Evidence windows-original-capture.json keeps replacement,
delete, rollback, native qualification and UI use explicitly outstanding.

Stage-73 corrects normal quit to gate only active session ownership, while local
storage refusal and recovered metadata continue blocking mutations. Eight actual
Linux PTYs80/120 prove inactive quit/terminal restoration with zero POSTs and
preserved pending/foreign bytes, plus active q tracking and explicit Ctrl+C. The
prior executable reproduces q timeout. Locked workspace tests and Linux/Windows
GNU strict Clippy pass; Windows runtime remains separately gated. Evidence
quit-custody.json preserves the old packaging-controller incompatibility: its
missing HOME/XDG correctly denies its later mutation; no complete cross-source
package pass is claimed.

Stage-74 stages V3 insertion after positively completed Windows original capture.
The same original exclusions and native no-replace rename preserve the pinned V2
original and any foreign destination. Exact original/inserted bytes and identity
are rechecked; repeated outcomes are cached and ambiguity retains real native
call state. Both settlements refuse while the original remains pinned. Tests for
success, collision, reported ambiguity and missing capture compile/link with full
Windows GNU strict Clippy/fmt; they have not executed. Linux Clippy passes.
Evidence windows-captured-replacement.json leaves cleanup, rollback, clear and
Windows UI enablement explicitly pending.

Stage-74 review correction binds both application caches to immutable original
presence before returning any cached result. Mixed opposite-kind calls refuse
without modifying the valid cache or bytes, including after absent settlement.
The three native mixed-call controls compile/link and Windows GNU strict Clippy
passes; actual native execution remains outstanding.

Stage-75 stages explicit original-handle disposal only after positive captured
replacement. Current replacement and pinned original identities/bytes plus held
exclusions precede native original deletion; positive once-only close and named
absence permit separate applied settlement. Invalid early disposal cannot poison
later valid use. Tests compile/link full V2→V3 generation3 reopen and actual-close
reported ambiguity with retained owner/delete buffers and no retry; they have
not executed. Windows GNU/Linux strict Clippy and fmt pass. Evidence
windows-original-disposal.json retains native execution, rollback, clear and UI
enablement as outstanding gates.

Stage-76 stages explicit capture rollback before any insertion attempt. It uses
only the original held object, exact original bytes/identity and native no-replace
rename; successful original-name binding plus pinned-name absence enables existing
unchanged settlement. Collision preserves both objects; ambiguity retains native
calls/owner and marker without retry. Native success/V2 reopen, collision and
actual-success-reported-error controls compile/link with Windows GNU strict
Clippy/fmt and Linux Clippy, but have not executed. Evidence
windows-capture-restoration.json leaves post-insertion rollback, clear, native
qualification and UI adoption separate.

Stage-77 stages immutable Windows clear preparation with validated exact V2/V3
original and null journal replacement. Replacement entrypoints refuse clear
intent before cache lookup, including after unchanged settlement. Native tests
for preserved bytes/no rename or delete, malformed refusal and shared journal/
record reopen compile/link with Windows GNU strict Clippy/fmt and Linux Clippy;
they have not executed. Evidence windows-clear-preparation.json leaves native
clear, fresh semantic permit integration and UI activation outstanding.

Stage-78 stages dormant guarded Windows clear. The actual SDK SavedCleanup is
retained by the original owner and rechecked for fresh session/same metadata
after hooks immediately before native capture. Positive absence, pinned original
disposal, journal settlement and final release are all required for success.
Seven native child modes compile/link: success, wrong owner, early/at-capture
retirement and capture/original-close/final-release reported ambiguity. Original
owner/grant/call buffers and cached errors remain held on uncertainty. Windows
GNU/Linux strict Clippy and fmt pass; these native tests have not run. Evidence
windows-guarded-clear.json preserves shared SDK TTL-proof provenance and keeps
Windows UI enablement pending native/interop/terminal qualification.

Stage-79 stages a real Windows Go/Rust interoperability gate with unchanged Go
store code compiled through a test-only overlay. Generated cases cover absence,
V2/V3, both directions of held exclusion, ready journal reads and SDK guarded
clear followed by Go read. Native child environments use empty PATH/private
homes; Go only builds the reference helper. Rust example/SDK and Go helper
cross-link as PE x64, strict Windows GNU/Linux Clippy/fmt pass, and the controller
refuses Linux before fixture creation. Initial local missing-target ELF selection
was caught by its PE guard, preserved and corrected. No cases have run on native
Windows; evidence windows-interop-gate.json keeps the CI gate and UI enablement
explicitly pending.

### Stage80 · Hosted Windows ambiguity injection correction
Actual a409 Rust Stack run52007539656 passed Linux and macOS; Windows passed
51 of53 SDK library cases and failed two new ambiguity controls before the
interop step. The close hook injected on temporary inspection-handle close
instead of retained-original disposal. Tests now pin the original native
handle before injection and preserve all delete/close/marker assertions.
Production code is unchanged. Windows GNU test binary links and strict
workspace Clippy passes locally. Actual Windows correction and Go interop
execution remain gated; dormant native custody is not enabled in the UI.

### Stage81 · Actual hosted Windows generated storage
Exact1772fd2 Rust Stack52016058497 passes all three native jobs. Windows x64
passes all53 SDK library tests, including actual absence/captured replacement,
SDK guarded clear, preparation, close/release uncertainty, refusals and byte
preservation. The unchanged-Go interoperability step passes Rust→Go three cases,
Go→Rust one, mutual exclusion, guarded-clear readback and empty-PATH native child
execution. windows-hosted-storage.json pins the actual receipt and full job log.
This resolves the staged storage execution gate only; native APIs stay dormant
in production UI. Post-insertion rollback, actual Windows mutation UI and broader
host/backend parity remain distinct outstanding requirements. Earlier a409
failed controls and their correction remain retained evidence.

### Stage82 · Dormant inserted-replacement rollback capture
Next scope pins the positively applied replacement under a fresh private name,
retaining the already captured original and canonical absence. It is preparation
for rollback only; original restoration, displaced replacement disposal and
settlement remain separate. Mixed apply/dispose/settlement calls must refuse
rollback state before older positive caches. Actual Windows success/uncertainty
execution remains required, and UI activation is unchanged.

### Stage83 · Dormant rollback preimage restoration
Following positive inserted-replacement capture, restore only the pinned exact
original to canonical absence using no-replace native rename. The displaced
replacement remains held and the publication marker stays pending. No disposal,
settlement/release or UI authority follows; require actual Windows success and
uncertainty proof separately from cross-compilation.

Stage83 review correction: an earlier inserted-capture cache must not return Ok
after any restoration attempt has advanced the phase. Guard restoration outcome
before that old cache, retain capture idempotence before restoration, and refuse
recapture after successful/colliding/uncertain restoration without another native
rename. Source review found this gap; Windows execution of the new regressions is
still pending. The restoration call preserves its own cached primary outcome.
Stage83 regression follow-up: the first correction guarded production correctly
but omitted recapture assertions in the error-mode branches. The native child
now performs one common post-restoration recapture refusal across all three
modes, reading the actual live or retained original owner's rename count before
and after. Pre-restoration idempotence remains covered. Compile/link checks are
positive; no native execution result is fabricated for these pending cases.

### Stage84 · Dormant rollback replacement disposal
Dispose only the held displaced replacement after positively restoring the
original, using the existing native deletion/close protocol. Keep the canonical
preimage, exclusions and publication marker; no final settlement/release or UI
activation follows. Refuse restoration's prior cache after cleanup advances.
Actual Windows success and close-ambiguity execution remain mandatory.

### Stage85 · Dormant explicit rollback settlement
After positively preserving the original and disposing the displaced replacement,
verify canonical identity/bytes and all known private-name absences. Reuse the
existing settled/ReadyToRelease and once-only final release path, with unchanged
effect and exact preimage. Prior cleanup cache closes when settlement starts.
Native execution, Go readback and Windows production UI stay separately gated.

Stage85 CI correction: ordinary Go test discovery compiled the qualification-only
overlay as an unrelated package and failed on its internal storage symbol. Keep
the unchanged fixture as `.go.txt`; the explicit Windows overlay still supplies
it to internal/app. This changes no storage method or qualification assertion.

### Stage86 · Generated rollback interoperability gate
Add native helper rollback for existing V2/V3 and actual unchanged-Go exact read
under the settled journal. Existing publication, reverse reader, exclusions and
clear assertions remain. Actual Windows execution is pending; this is not UI
activation or broader host qualification.

### Stage87 · Dormant Windows local effect reporting
Add a closed local publication effect to original owner/error snapshots, retaining
uncertainty before mutations and positive classifications only after readback.
This is metadata for later durable-store integration, not settlement, service
effect or Windows UI activation. Native execution remains required.

### Windows owner admission and unchanged-Go compatibility · Core #2740

Exact native run 52877577703 at `56a52d6c270bc1d4bd672d0cc3950d072970696e`
passed the dormant shared reducer and unchanged-Go generated interop on native
Windows x64 and ARM64: 42 machine-verified PE images, five selected driver and
ten selected adapter tests, nine doctests, Rust→Go 3, Go→Rust 1, rollback→Go 2,
mutual exclusion and guarded clear. This historical test-only result is not
production admission or UI qualification.

The stricter owner/DACL candidate exposed group-owned generated fixtures; run
52882260645 at `d4bd533349d6481584c697a7d256c6f4200ff061` had four failures on
each host after generated ACL negative controls passed. The current branch
corrects a stale record handle reference only after positive close and original
name absence, keeping uncertain closes retained. This correction requires its
own native evidence. Independently, run 52882260732 executed the unchanged Go
owner on both native hosts without changing its objects: the token default and
Go-created directory, custody and record owners were all Administrators, not
the current token user. A normal non-elevated same-user session has not yet
been observed. Those group-owned Go objects must be refused and preserved under
WIN-STORE-2; this is a compatibility limitation, not successful migration or
permission to repair existing data. No production Windows chooser, installed UI,
release or publication is claimed.
