# Active · #374 · Rust configuration, administration and service mutations

Development under Core #2379; preserves the seven Rust Lab workspaces.
Integration prerequisite: normally merged #373 authenticated session ownership.
Managed terminal attachment/custody belongs to #375; publication belongs to #376.

## FORM-1 · Typed admission

Port Go's admitted operator/v2 form, capability, selector, constraint, catalog,
payload/reference and source-revision semantics before exposing a write. Use
bounded, closed object DTOs, not generic rendered records, as mutation authority.
No arbitrary selector, path, command, provider field or raw secret is admitted.
Missing/denied/unsupported data has an accessible truthful error path.

## SERVICE-1 · Service and declaration parity

Preserve existing start/stop/restart and Catalog install/register/update behavior.
Add advertised configure/reload, retain-data removal, setup step force/manual
selection and schema/payload-reference declared actions. Only current Core grants
and server-issued plans authorize dispatch. An exact typed phrase consumes one
immutable plan once. Recheck actor/workspace/client context, current definition,
generation/model epoch, inputs, expected revision and expiry immediately before
one execute. Refuse changes; never regenerate and silently submit another plan.

## CONFIG-1 · Edits and history

Implement admitted scalar and catalog configuration edits, add/remove/unset and
batch review. Enforce closed selectors and Core constraints/handles. Review all
staged changes before typed confirmation. External editor support is restricted
to admitted public scalar fields and owned temporary files; no direct host/service
engine or user file rewrite. Backups, redacted diffs and guarded restore retain
Core's exact identity and conditional revision. No secret reveal or hash/prefix copy.

## ADMIN-1 · Runtime and recovery

Expose only advertised runtime start-all/stop-all/reload/autostart and service
recovery doctor, with scoped typed confirmation, fresh conditional admission,
ordered targets and durable result readback. Security/MCP authorization stay
read-only. Broker reveal and KV writes remain browser-owned under #275/#277.
Read-only views are not missing mutation buttons and grant no write permission.

## REVIEW-1 · Metadata and Activity

Port favorite/layout review (including the unchanged Go automatic layout-reset
input, while preserving the existing null/clear controls) and Inbox read/visibility, Queue acknowledge/defer,
and Queue plan execute using their actual source revisions and route/filter/actor
bindings. A UI review never substitutes for Core's result. Queue plan execution
uses the server's typed phrase and a fresh complete matching page, never a
rendered row or a manufactured grant.

## RECOVERY-1 · Custody and postconditions

Follow durable operations to their actual terminal results, re-read the relevant
source and validate the requested postcondition. Advertised cancellation needs
its own review and fresh eligibility; accepted cancellation is not completion.
Pending/uncertain submissions remain bound to the original actor/target and block
connection switching/logout. Cancellation review uses the original accepted root,
fresh root/context checks and the exact shared empty request body. A possible
cancel dispatch is retained once per session across receipt clones and reads;
unknown acknowledgements never erase the root, authorize another POST or imply
completion. Cross-restart cancellation authority is not inferred from that flag. Never replay a submitted effect on refresh, reconnect,
read failure, retry, navigation, profile switch or recovery. Preserve existing user
records; no automatic live data migration or foreign-state deletion.

Retained recovery uses the established configuration filename and compatible V3
metadata plus native arbitration. V2 stays byte-preserved until its legacy
connection/context binding is established. Read-only V3 reconciliation reads only
the saved root, checks exact context before and after, and validates scope,
action and service identity. It confers no dispatch, retry, cancellation or clear
authority. A recovered root cannot reconstruct omitted private intent, so effect
postconditions remain unverified; no list or timestamp inference is permitted.

The native local-store port preserves the existing two-slot SLARC001 custody
format (65536 bytes per slot, 48-byte header, exact native integer facts),
consecutive generations, full digest/reserved/padding checks and refusal of any
torn nonempty slot. Public safe-number JSON parsing is not suitable for private
native identities. A ready record alone never proves last kernel-owner release.
Platform acquisition must hold original parent and same-file exclusion, verify
all native identities/body preimages, honor publication/recovery markers and
retain uncertain effects/releases without retrying close or reclaiming markers.
Write eligibility additionally requires a single link and exact0600 permissions
including absence of setuid/setgid/sticky bits, checked against current held and
named facts before each write. This is stricter than unchanged Go's &0777 check
and absent nlink guard; aliased/special-bit files are preserved, not repaired.
Format/reference proof precedes local file access. No generic atomic-rename
replacement, separate Rust store, stale-lock cleanup or inferred migration.

Read-only native record inspection holds both kernel exclusions, requires the
frozen ready custody/preimage and real identities, refuses existing publication
or recovery markers, and reads exactly the no-follow bounded regular record.
It preserves V2/V3 bytes, never migrates/clears, and does not advance the journal
or create publication markers. Read-only inspection is not a write transaction.

## PROOF-1 · Contract, keyboard and native evidence

Map every admitted flow in MUTATION-PARITY-374.md to a route, requirement and proof.
Use positive/negative isolated contracts, source drift, denial, malformed data,
wrong/expired phrase, failed postconditions and uncertain execution. Exercise the
actual native binary with empty PATH, controlled HTTP/Core fixtures, keyboard and
80×24/120×36 bounds. Keep fixture, actual Core, hosted/native platform and release
qualification claims separate. Preserve protected existing tests. No live user
writes, release or publication. Spec/backlog precede each capability expansion.

Private preparation staging may durably write the established custody phases and
create the exclusive publication directory only after fresh preimage and strict
file checks. Preparation alone never changes the product record. Explicit
no-apply settlement must read back each journal slot, preserve original record
bytes, remove only the held marker identity, and prove normal final release;
unsettled/drop/error retains original objects, marker and prepared evidence.
This staging does not qualify replacement, clear, rollback or UI persistence.

Replacement publication is a separate explicit operation on the prepared owner.
It preserves a verified private original preimage, prepared replacement and
compatible recovery marker; rechecks current target/absence and all original
identities; uses no-replace installation when originally absent and atomic swap
when present. Cooperative original exclusions delimit the atomicity claim;
noncooperating namespace mutation is refused when observed, never inferred away.
Applied record effects and cleanup/release uncertainty remain distinct. Rollback
may restore only the held verified preimage with exact named identities and
readback/durability, otherwise preserve all evidence and retain ownership.

Explicit native clear requires exact expected existing record bytes and fresh
private-file/preimage checks; it preserves a verified original backup and clear
recovery marker before removal. The original named entry is moved without
replacement to a private capture name recorded in the existing preparedName
recovery field; observed substitution preserves the captured foreign bytes.
No target unlink is used to claim atomic identity CAS. Absence is freshly checked and directory sync
must succeed before ClearApplied. Restore uses only the verified held backup and
no-replace publication, never overwriting an appeared record. A known clear and
uncertain cleanup remain distinct, with no automatic retry. This local primitive
is not semantic cleanup authority: UI may clear only after exact accepted-root,
actor, endpoint and operation-specific postconditions, including runtime target
roster and autostart choice; unknown/interrupted remains pending.

Receipt metadata emission takes immutable accepted receipt identity/context only,
through the closed V3 codec. Service receipts include serviceId; runtime receipts
include scope=runtime and omit serviceId. No endpoint, credential, request body,
confirmation, idempotency key, private plan or postcondition intent is serialized.
Emission and same-owner comparison confer no clear or execution authority; an
identical decoded owner preserves existing byte spelling instead of rewriting it.

Legacy V2 restoration requires the exact connection name and unchanged canonical
Go context digest around an exact-own-ID operation read. It may return a closed
V3 proposal from that authoritative root; no list lookup, submission, clearing or
filesystem mutation occurs. Only a current UI/reducer epoch with fresh context
and exact original-byte custody may later publish it. Failed legacy reads keep
V2 bytes intact; settled metadata never reconstructs lost private postconditions.

Automatic local cleanup uses a short-lived, nonconstructible permit from a fresh
same-root live receipt, the current session and its original private intent.
Unknown/interrupted, failed or unverified outcomes produce no automatic permit.
Runtime permits retain the exact accepted target roster and original autostart
choice; metadata-only restored observations cannot recreate these inputs. Scalar
configuration, restore hash, Queue projection/runtime and applicable service
readbacks must match. Authoritative successful command/doctor/download/reload
receipts may retire local metadata without claiming independent external effect
verification. Permit expiry or local session retirement refuses later clearing.

Reviewed local retirement is separate from automatic cleanup. A resolved V3 root
may be reviewed and retired only through a fresh same-root/context read, an exact
local typed phrase, another fresh same-root/context read and current session.
The proposal expires after one minute and the resulting local permit after ten
seconds. Wrong phrase, stale actor/session/root or unknown/interrupted denies
retirement. This retires local metadata only: it submits no backend action,
infers no lost private postcondition, and grants no replay/cancel capability.
Legacy requires a separately accepted current migration proposal first.

The guarded native clear consumes the original typed cleanup permit, compares
its decoded owner to the exact prepared original, and rechecks freshness/session
at the final capture boundary after staging. The actual permit and check facts
stay with original native ownership on refusal; no retry or substitute permit is
inferred. UI must also precheck freshness before preparation to avoid starting a
known-expired transaction. The lower raw file primitive remains explicit and is
not automatic cleanup authority.

Production persistence wiring uses one shared metadata store across connection
epochs. Admission checks the exact original local bytes before execute. Accepted
roots remain visible if publication fails; failures block later mutations and
retain local evidence. Only live typed cleanup permits reach guarded native
clear, with a freshness precheck before preparation. Polling an already retired
root cannot recreate its record. Native terminal fixtures use owned configuration
roots, preserved for failure diagnosis; default user configuration is excluded.
Linux/macOS use the shared platform config directory and filename; unsupported
native custody backends remain explicitly unavailable rather than falling back
to unchecked filesystem writes.
Hosted macOS configure/reload terminal proof must use its actual native config
location below a newly generated canonical private home, never the runner's
normal HOME. Existing Linux XDG fixture semantics and explicit alias-refusal
fixtures remain unchanged. Native macOS execution is required before reporting
that host's keyboard, custody publication or guarded-clear proof as passed.

Execute admission retains the original native parent and custody-file exclusions
through the backend response and publication. Releasing and reacquiring between
these phases is insufficient. Accepted metadata consumes that same original
reader into prepared publication; no second local client can admit the same
absence. Unknown dispatch retains its original exclusion in the live process
without inventing a root, serialized request body or retry capability.

Local retirement success is the explicit outcome of a guarded native ClearApplied
with positive release. Fresh absence, an expired grant or a failed attempt is
unconfirmed; an unlocked/empty store never substitutes for observed clearing.
External disappearance between review and submit performs no journal transition
and must not render local-retirement success.
If a settled in-session receipt still has retained metadata, F5 must provide the
same explicit fresh metadata-only root read offered after reopening, without an
application restart. That user choice discards private continuation state and
cannot resume a batch. Failed resolved roots still require explicit reviewed
retirement; unknown/interrupted roots keep their tracking and retained metadata.
Local storage faults and recovered metadata block mutations, not ordinary quit.
With no active/in-flight/uncertain session, q must exit and preserve stored bytes,
including when configuration storage is unavailable. Active session custody keeps
q in operation tracking; the existing explicit Ctrl+C exit remains unchanged.

V2 UI restoration uses the actual selected metadata profile name (the established
`default` launch identity, or `interactive` for an explicitly edited session),
never a label inferred from the endpoint, credential or saved file. The transport
worker returns the typed legacy observation and V3 migration proposal only.
Publication belongs to the current UI epoch and uses exact original V2 bytes
under fresh native exclusions. A stale reducer epoch cannot publish a proposal;
context/name denial, changed bytes or native failure preserves V2 and blocks
further mutations. Migration is not cleanup or recovery of private intent.

A legacy restore callback may finish only its matching in-flight read epoch.
Stale callbacks release their own obsolete read, but cannot reset a newer busy
command or its error state. Legacy transport failures follow the same fence;
only a current failure may affect current session/authentication presentation.

First live startup may initialize missing configuration ancestors through an
explicit native bootstrap entrypoint. Each missing component is created with
0700 relative to the retained original parent handle, reopened without following
links, checked for current ownership/private mode and synced with its parent.
Existing components are neither chmodded nor repaired. The normal owner/record
entrypoints retain their final-component-only behavior; later refreshes cannot
silently bootstrap a vanished ancestor. Failure may leave owned empty directories
and preserves diagnostics; it grants no operation-record publication or cleanup
authority and claims no atomic namespace rollback. Demo/help/version do not
initialize configuration storage.

Windows custody is staged separately from UI admission. Initial native ownership
must follow the unchanged Go NtCreateFile contract: drive-letter NTFS only,
original no-reparse directory chain, exclusive final directory and persistent
custody file, native relative child opens, write-through/synchronous prerequisites,
private owner/System creation ACL, bounded frozen journal read and once-only
original-object release. The established Windows journal binds both identity
and exclusionIdentity to the persistent custody file (POSIX uses the directory
for exclusionIdentity); no cross-platform identity substitution is permitted.
Failed returned handles are observations, never close authority. Unknown close
retains the actual original owner and call buffers, with no numeric-handle retry.
This stage grants no operation-record publication/clear or Windows UI writes.
Before any later Windows write, absent-slot admission must recheck the original
held parent/custody binding, both marker absences, exact journal bytes and fresh
metadata absence without releasing either exclusion. Persistent custody must be
a regular writable single-link object; rejecting multiply linked custody is a
stricter write precondition than the unchanged Go reader. Admission itself must
not write a marker, journal or metadata, and supplies no backend execution grant.
The next dormant Windows transaction stage may prepare a closed V3 replacement
intent under the original reader, with exact-byte/identity preconditions, a
create-only publication marker and alternating checksummed journal slots. It may
settle without applying the replacement, preserving the original metadata bytes.
Marker deletion must target its original held native object and confirm named
absence before ReadyToRelease; only then may original exclusions close. Failed
or dropped dirty preparations retain the original owner, native call arguments,
written/readback buffers and marker/journal evidence; no automatic recovery,
publication, clear, replay or completion on drop is authorized by this stage.
A following dormant primitive may apply a closed replacement to an originally
absent Windows metadata name only. It must write/sync/read back a create-only
private temporary through its original handle, retain its same-directory parent
tuple, deny third-party delete sharing and use native FileRenameInformationEx
with replacement disabled. Fresh absence is rechecked immediately before rename;
any later collision is refused without overwriting the new name. Genuine native
status/IO and aligned UTF-16 input buffers survive uncertain results. Repeated
calls use one cached outcome. Successful application keeps the publication marker
and prepared journal unresolved until separately implemented settlement; no UI,
existing-record replacement, clear, rollback or automatic recovery is enabled.
Explicit settlement of a positively observed absent-name application is a
separate step: revalidate current named bytes/identity, journal the applied effect,
remove only the original marker, verify absence, sync/read back ReadyToRelease,
then release original exclusions once. Any settlement or final-release ambiguity
keeps the genuine error/owner and one cached outcome. This remains dormant until
native Windows proof and supplies no semantic cleanup or backend authorization.
An existing-record capture prerequisite may move only its original held object
to a fresh same-directory private name with replacement disabled. The reader
denies delete/write sharing while live (stricter than the Go reader), preventing
other openers from relocating that source. Rejoin exact original bytes/identity
before capture and verify pinned bytes and original-name absence afterward.
Captured state cannot use unchanged/applied settlement until separately resolved;
dirty drop or ambiguous capture retains originals and marker/journal evidence.
This stage adds no replacement, deletion, automatic rollback or Windows UI use.
Reference: internal/app/operator_store_windows*.go; Microsoft NtCreateFile and
GetVolumeInformationByHandleW documentation. Native Windows execution and full
backend/host qualification remain mandatory before adoption.

The staged Windows saved-record reader owns the same original NTFS exclusions
through bounded exact-byte inspection. It refuses either publication marker,
reparse targets, empty/oversized/changed metadata and journal/preimage mismatch.
V2/V3 decode does not migrate, clear or advance the journal. Actual failed/read
prefixes and native information calls stay private with the original owner.
Native execution/interop and write-layer proofs are still separate gates.

A captured-existing replacement primitive may insert only a validated V3 body at
the now-absent original name with replacement disabled. It requires the positively
completed original capture, rechecks pinned original bytes/identity before and
after the insert, and preserves the private original, marker and original owner.
Collision or ambiguous insertion retains both original evidence and actual native
call state without retry. Applied settlement must refuse while the pinned original
still exists: cleanup/rollback and native execution remain separate obligations.

Cached Windows application results remain bound to immutable original presence:
the absent primitive always refuses an original existing record and the captured
primitive always refuses original absence, even after successful application or
settlement. Mixed calls must preserve cached outcomes and all bytes; they cannot
convert a result into authority for another original-kind precondition.

Explicit pinned-original disposal after positive existing replacement requires
both successful cached capture/insertion, exact current replacement and original
identity/bytes, and the same held exclusions. Delete only the pinned original
through its original native handle; verify private-name absence and a positive
once-only original close before permitting applied settlement. Failure retains
marker/journal and original call buffers; no retry, rollback or UI adoption is
inferred. Native Windows success and controlled actual-close ambiguity must run
before the path can be enabled.

An explicit pre-insertion Windows capture rollback may restore only the original
pinned object to the still-absent record name with no replacement. It requires a
positive capture and no insertion attempt, revalidates exact original bytes and
identity, and permits unchanged settlement only after positive restored binding
and private-name absence. Destination collision preserves foreign bytes; ambiguous
restoration retains original exclusions and marker/journal without retry. This
adds no rollback after inserted replacement, automatic recovery or UI authority.

Windows exact-byte clear preparation must be a distinct immutable intent, with a
validated original record and null replacement in the shared V1 custody journal.
Replacement application methods must refuse this intent before consulting caches.
Preparation alone never captures/deletes metadata; unchanged settlement preserves
exact V2/V3 bytes. Native clear, fresh SDK permit at capture and final cleanup
remain separately required before UI use.

The dormant Windows guarded clear consumes the original nonconstructible SDK
SavedCleanup, checks same-owner metadata/session/TTL on entry and again after
test hooks immediately before actual native record capture. The original owner
retains this permit and private check observations. Only positive capture, exact
absence, original-handle disposal, prepared/settled/ReadyToRelease readback and
positive final release may report success. Expired/retired/wrong-owner grants,
unknown capture/disposal/release and restored records without authority cannot
clear. No Windows UI enablement follows from compiling these methods.

Native Windows interoperability qualification uses generated owned fixtures and
a test-only overlay compiling the unchanged Go storage implementation. Hold
original Rust/Go owners concurrently to prove mutual exclusion, then positively
release and cross-read exact V2/V3 bytes and ready journals in both directions.
The native Rust helper is a test example, never an installed operator command.
Go is required only for compiling the reference helper, never the product or
its empty-PATH execution. Hosted native execution must be observed before credit.

### Windows post-insertion rollback capture (dormant)
After a positively captured original and positively inserted replacement, an
explicit rollback-capture may move only the held, exact current replacement to
a fresh private same-directory name using no-replace rename. Require original
and replacement bytes/identities, exclusions, marker and no cleanup/restoration
or settlement attempt. Keep both original objects and native buffers pinned;
positive capture establishes named absence only, not restoration or rollback
completion. Cache the native outcome once; uncertainty retains exclusions,
marker/journal and original call evidence. Other apply/dispose/settlement entry
points must refuse rollback intent before consulting previous success caches.
No delete, original restoration, final release, automatic recovery or Windows UI
activation follows from this stage. Real Windows execution remains mandatory;
cooperating custody does not promise atomicity against arbitrary namespace edits.

The next dormant rollback-restoration step requires positive inserted capture,
exact current absence and both pinned original/replacement objects. It may
no-replace rename only the original preimage back to the canonical record name,
then verify exact original identity/bytes and absence of its private name. The
inserted replacement stays pinned privately; no disposal, settlement or release
follows. Cache success/error once; collision preserves the foreign canonical
object, and native-success/reported-error retains original call buffers and
pending marker with no retry. Existing application/settlement entry points must
remain refused throughout rollback. This is not rollback completion or UI use.
An attempted rollback restoration also closes the earlier inserted-capture phase:
recapture must refuse before its prior positive cache, whether restoration
succeeded or became uncertain. Pre-restoration capture remains once-only and
idempotent; no earlier cached success establishes a later canonical absence.

### Dormant rollback replacement disposal
Only after positive inserted capture and original restoration may the original
held replacement handle be disposed. Revalidate canonical exact preimage and
private replacement bytes/identity, exclusions and marker; use the same retained
native disposition/once-only close protocol as existing captured-original
cleanup. Verify private-name absence before clearing its held target. Cache any
uncertainty and retain original buffers/exclusions/marker without retry. Earlier
restoration must refuse once this cleanup phase is attempted, before its old
success cache. This deletes no canonical record and grants no semantic cleanup,
settlement/release, automatic recovery or Windows UI authority. Native V2/V3
preimage preservation and actual-close ambiguity remain required host cases.

### Dormant explicit rollback settlement
Only positively completed capture/restoration/disposal may settle a rollback.
Revalidate the exact original canonical object/bytes and absence of every private
name created by this intent, then use the existing settled/ReadyToRelease journal
readback, original marker disposal and positive final-release path. Record effect
unchanged and preserve exact V2/V3 preimages. Cache final success/uncertainty once;
cleanup must refuse after settlement starts before its earlier cache. Unknown
release keeps original owner/evidence without retry or a confirmed-release claim.
No automatic completion, semantic service result, restored-record auto-retirement
or Windows UI enablement follows. Actual Windows release/ambiguity and unchanged
Go readback remain mandatory before adoption.

### Qualification fixture discovery correction
The Windows unchanged-Go overlay source must not be discovered as a standalone
Go package by ordinary `go test ./...`. Store the exact fixture body as `.go.txt`
and map it into the unchanged internal/app test package only through the explicit
qualification overlay. Preserve actual storage calls and native host proof gates.

### Native rollback reference readback gate
Extend only the generated Windows qualification helper with an explicit existing
record rollback mode: apply, capture the inserted replacement, restore original,
dispose the displaced replacement and explicitly settle. The actual unchanged Go
storage reader must then accept exact original V2 and V3 bytes under the shared
journal, with live mutual exclusion still enforced. Preserve original publication
and clear cases; no UI activation or native host credit until actual execution.

### Dormant Windows local effect reporting
Retained Windows custody errors need a closed local effect classification for
future durable-store integration: unchanged, replacement applied, clear applied
or unresolved. Enter unresolved before namespace mutation; report applied only
after exact named/held bytes and identity checks. Positive preimage restoration
returns unchanged only after readback. Preserve that classification through
journal/disposal/release errors without treating it as confirmed settlement or a
service-operation effect. Keep Windows production UI disabled and require native
success/uncertainty controls before adoption.

### Windows durable-store production integration · WIN-STORE-1..5

- **WIN-STORE-1 · Reconciled primitives.** Integrate the reviewed dormant
  Windows replacement driver and test-only shared-store adapter from #393
  `331a22d62f52a0087544a1c4a06f5bf5632b216f` and #394
  `04ab879d417081844691e65c204a69747463271e` by narrow attributed changes on
  current develop. Preserve intervening develop functionality and both source
  branches. Actual Windows x64 driver/adapter and unchanged-Go interop receipts
  are historical prerequisite evidence, not production or ARM64 qualification.
- **WIN-STORE-2 · Native custody.** Production Windows configuration selection
  must use the established Go-compatible location and record format, private
  native owner, parent/file exclusions and original held identity. Validate
  owner, DACL, no reparse or foreign alias, first-run creation and existing
  records. No unchecked filesystem fallback, live migration, weakened refusal,
  implicit deletion or path-based trust replaces native ownership.
- **WIN-STORE-3 · Effect and cleanup.** Consume the same admitted owner through
  execute and publication, preserve uncertain effects and failed release without
  retry or invented metadata, and enable exact typed permit-guarded clear and
  V2 migration only with the existing freshness and identity contracts. Preserve
  foreign, malformed, stale, substituted and indeterminate data and evidence.
- **WIN-STORE-4 · Compatibility and crash.** On genuine native Windows x64 and
  ARM64, verify first-run, held exclusion, publication/reopen, crash/reopen,
  original Go interoperability in both directions, replacement/rollback,
  guarded clear, migration, ambiguity and ACL/owner refusals. Observe complete
  owned process exit before reopen; PID or delay alone is not proof.
- **WIN-STORE-5 · Installed keyboard.** Use the actual installed Rust client,
  verified Core images and real ConPTY keyboard at 80×24 and 120×36 to prove
  selected service, available reload, exact confirmation, one execute, durable
  readback, recovery and no replay. Keep Core #2740 and any unexercised matrix
  gaps open until exact-source native receipts pass; no product release or
  publication follows from this prerequisite.

**WIN-STORE adoption gate.** The earlier instructions to keep the Windows
production UI disabled remain in force until the WIN-STORE prerequisites are
proved; they describe the dormant stages, not a permanent prohibition. A
candidate may enable the existing shared-store path only after native generated
x64 and ARM64 evidence establishes the owner/ACL, Go interoperability,
first-run, exclusion, publication, recovery, guarded clear, migration and
uncertain-effect contracts above with negative controls. The candidate may
then be exercised with separately generated private installations and the
actual installed keyboard journey. Integrating that production path into
`develop` additionally requires passing exact-candidate installed keyboard and
recovery evidence on both hosts, distinct review and ordinary protected checks.
Missing or ambiguous proofs keep the path disabled and the issue open.
Generated private trials authorize neither publication nor any change to live
user state or release/default rollout; promotion remains a separate owner act.

**WIN-STORE-2 private descriptor contract.** Before reading or mutating an
existing Windows store, validate its original held directory and state-object
handles using the current process token user and each object's owner and DACL;
repeat checks at the existing custody validation boundaries. Require a non-null
DACL and a verified current-user owner. Permit sensitive read/write authority
only to that user, LocalSystem, or the Go-compatible Owner Rights SID when the
same held object's owner is already verified as that user. Refuse broader
principals, null/malformed descriptors and unsupported ACE forms without
repairing, deleting, migrating or exposing preserved bytes. Apply equivalent
checks to privately created objects before use. Retain original handles and
uncertain native outcomes on failures; no pathname-only ACL query supplies
ownership authority. Native generated tests must cover the unchanged Go
`D:P(A;;FA;;;SY)(A;;FA;;;OW)` descriptor, a foreign-readable/writable DACL,
null DACL, unsupported ACEs where constructible, ACL changes across custody
boundaries, and a mismatched owner when the runner can create one; report any
unavailable negative control explicitly. This stricter refusal is not permission
to rewrite legacy data or silently grant access.

**WIN-STORE-4 controlled owner-choice fixture.** A separate generated native
Go-to-Rust trial may select the existing current user as the default owner only
inside an isolated fixture process, before the unchanged Go store creates any
objects. First prove the fixture's token is distinct from its parent and runner;
if isolation or a supported ordinary API is unavailable, stop this trial and
record it as unavailable. Do not alter identities, groups, privileges, sessions,
credentials, runner security settings, or existing objects. Verify the actual
new objects' owner and DACL before Rust opens them, then verify the unchanged Go
record through the native Rust adapter after the entire Go job exits. Preserve a
parallel stock-token elevated-owner refusal control. Label this controlled
owner-choice evidence separately; it does not establish ordinary non-elevated
session coverage or justify repairing or admitting a foreign-owned legacy store.

**WIN-STORE-2 local volume admission.** Before opening a configured store,
reject relative paths, UNC and Windows device or verbatim namespaces, and
volumes reported as remote, unknown or unavailable. Admit only ordinary local
fixed or removable drive roots before the existing NTFS and held-handle checks;
then require a successfully completed device-information query on the held root
showing a local disk filesystem before any relative open or creation. Retain the
query buffers and owner on uncertain completion. Namespace rejection is pre-I/O;
a drive remapping race may still open the root, but no relative operation or
mutation is allowed before held-root validation. Native tests exercise namespace
classification without opening those paths and retain fail-closed volume-type
controls. This does not qualify roaming-profile or network-backed stores.
