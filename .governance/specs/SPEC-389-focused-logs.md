# SPEC-389 · Rust focused Logs keyboard workflow

Active / Development. Issue #389 under #376 and #263; Rust follow-up to the
shipped Go SPEC-272 LOG-1..5 contract. Isolated from develop 0bacdcd. No release,
Go runtime dispatch, new Core route or existing-state mutation.

## F1 · Bounded admitted model
Enter from current loaded L2 Logs focuses L3 only with a fresh admitted page;
the existing read epoch fences any in-flight receipt. Bind to the actual connection/view epoch, service, run/row identity,
stream and Core search selection. Local find never alters Core search. Retain
at most 10,000 admitted rows; append only contiguous suffix/prefix identity overlap
with unchanged row content and run. Empty/disjoint/replaced/ambiguous windows
start an explicit gap segment. Historical cursor pages remain separate snapshots.
Never infer forward continuity from repeated text or elapsed time; Core #2153
remains the lossless continuation/reset owner. Foreign/stale receives cannot
replace current viewer state or supply copy authority.

## F2 · Focused input and local matching
Preserve L3 f,/n/N,w,T,s,g/G,y and Esc ownership. Root/section keys and printable
text remain local while focused. Slash edits a bounded 256-byte grapheme-aware
query; Enter commits, Esc leaves as in the unchanged Go viewer, Ctrl+U clears.
Use complete nonoverlapping case-insensitive subsequence matches with byte spans
against the exact sanitized display text. Match count/row count/navigation and
highlight share one definition; version/query/scope caches cannot reuse stale
coordinates. Preserve same-scope query/options on Escape/reopen. Retire local query, counts
and navigation at real context/actor/profile/service/stream/Core-search intent,
before its reply; a staged query for the new source survives its delayed reply.
Stream changes retain wrap/time options, matching the unchanged Go viewer.

## F3 · Rendering and follow
Render bounded physical viewport only, preserving stderr and ERROR/WARN emphasis,
local match highlighting, wrap and timestamp toggles, selected-row/top/tail and
one-second visible follow. A paused/hidden/editor owner cannot publish a late
follow result; explicit source changes retire old receipts. Follow includes prior
rows only while their physical wrapped lines fit. Keep empty/error/stopped/gap
and expired states truthful. Existing L2 historical paging remains accessible.
No whole 10,000-row rendering allocation per frame; prove <=16ms frame budget with
a bounded 10,000-row generated corpus and actual compact/standard frames.

## F4 · Explicit copy boundary
Only y on a current, unexpired, selected admitted redacted log row may prepare a
single bounded OSC52 sequence. Recheck epoch/service/source/snapshot/row at the
actual stdout emission point. No copy from a stale/error/busy/foreign page, search
editor, demo placeholder or TERM=dumb. Never emit raw log controls; encode only
the same sanitized text used by display/matches, with no subprocess or shell.
Retain transient copy bytes privately; static diagnostics only. A successful
write/flush proves sequence emission, not the host clipboard contents. SSH and
other-host capability proof remains #280; no automatic clipboard effect.

## F5 · Verification and delivery
Compare finite local matching/input cases against unchanged Go semantics, including
Unicode, repeated rows, overlap/disjoint windows, partial UTF8/graphemes, cursor
changes, expired/current source and copy refusals. Use generated real Core/log
fixture and actual native Rust executable at 80×24/120×36 for key ownership,
highlight, follow/search/stream, wrap/timestamps, OSC52 bytes and termios restoration.
Preserve existing typed log, cursor/refusal and workspace gates. Signed immediate
pushes, distinct exact-head review, develop PR/checks, normal eligible integration
under root custody, exact postmerge proof and issue/worktree closure. No full
host, SSH, forward-log, release or GA claim follows from source/unit proof.

## Acceptance evidence and limits

The unchanged Go overlay supplies 1,445 exact Unicode/fuzzy cases. Finite checked-in
Unicode facts remove runtime/build Go dependence. Cache/editor/render/copy and App
regressions cover grapheme navigation, delayed source receipts, historical resume,
exact row restoration and completed-frame emission. The final contract checkpoint
cb98680 passes 204 workspace tests (one performance test intentionally ignored in
debug), strict all-target Clippy and the separate optimized performance test.
The unchanged Go delayed-stream-query regression also passes.

Frozen cb98680 product and 14cb5e1 controller passed generated Linux keyboard
journeys at 80×24 and 120×36 against the pinned older Core bfc0dc5e composition.
The receipt proves actual log consumption, local query, editor-copy refusal,
stream labels, wrap, one exact OSC52 emission, follow/pause, terminal restoration
and captured original-actor drain. The 80-column case additionally waits for real
snapshot expiry and refuses copy. Highlight/timestamp/grapheme semantics have
unit/reference coverage; no independent clipboard-content acceptance is claimed.
A release TestBackend trial renders 100 frames over 10,000 retained 4096-byte rows
at 120×36, maximum 1720µs, below the 16ms bound; this excludes native terminal I/O.

The first native trial failed during generated workspace setup before keyboard
execution. Its private root remains retained; successful later receipts do not
erase that failed attempt. Image/source/dependency and receipt hashes are recorded
in evidence/389/native-final.json. The controller isolates HOME/config/state and
registries, empties runtime PATH and holds original pidfd/birth/image witnesses.

These receipts do not qualify current combined Core masking/privacy, lossless
forward continuation, other hosts, SSH or clipboard contents. Those remain their
own issues and gates. Final distinct review, required hosted checks, normal PR
integration and postmerge verification remain mandatory for this bounded feature.

The develop ffb69ec integration at cdac95a passes 391 locked workspace tests,
fmt and strict all-target Clippy. Its frozen debug executable independently
repeats the same generated 80/120 journeys and real expiry80 after the new custody
store is present. native-integrated.json retains the separate source/image and
receipt pins. The prior optimized renderer timing remains scoped to cb98680;
focused renderer sources are unchanged by this integration.
