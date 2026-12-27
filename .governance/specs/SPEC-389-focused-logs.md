# SPEC-389 · Rust focused Logs keyboard workflow

Active / Development. Issue #389 under #376 and #263; Rust follow-up to the
shipped Go SPEC-272 LOG-1..5 contract. Isolated from develop0bacdcd. No release,
Go runtime dispatch, new Core route or existing-state mutation.

## F1 · Bounded admitted model
Enter from current loaded L2 Logs focuses L3 only with a fresh admitted page;
the existing read epoch fences any in-flight receipt. Bind to the actual connection/view epoch, service, run/row identity,
stream and Core search selection. Local find never alters Core search. Retain
at most10000 admitted rows; append only contiguous suffix/prefix identity overlap
with unchanged row content and run. Empty/disjoint/replaced/ambiguous windows
start an explicit gap segment. Historical cursor pages remain separate snapshots.
Never infer forward continuity from repeated text or elapsed time; Core#2153
remains the lossless continuation/reset owner. Foreign/stale receives cannot
replace current viewer state or supply copy authority.

## F2 · Focused input and local matching
Preserve L3 f,/n/N,w,T,s,g/G,y and Esc ownership. Root/section keys and printable
text remain local while focused. Slash edits a bounded256-byte grapheme-aware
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
No whole10000-row rendering allocation per frame; prove <=16ms frame budget with
a bounded10000-row generated corpus and actual compact/standard frames.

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
fixture and actual native Rust executable at80x24/120x36 for key ownership,
highlight, follow/search/stream, wrap/timestamps, OSC52 bytes and termios restoration.
Preserve existing typed log, cursor/refusal and workspace gates. Signed immediate
pushes, distinct exact-head review, develop PR/checks, normal eligible integration
under root custody, exact postmerge proof and issue/worktree closure. No full
host, SSH, forward-log, release or GA claim follows from source/unit proof.

The first dormant checkpoint qualifies only F1 bounded row-identity retention
and F2 matching. An unchanged Go test overlay supplies 1,445 exact Unicode/fuzzy
cases; checked-in finite Unicode facts remove runtime/build Go dependence.
Focused input, rendering, copy authority and actual Core/PTY proof remain pending.

The next dormant checkpoint owns the segment inside its count cache, preventing
cache identity reuse across separate segment owners. Unchanged query/version
returns without scanning history; changed windows scan only new exact row stamps.
The bounded editor moves and removes whole graphemes. Local focus state owns its
query editing and repeated-match navigation; actual App/render/copy wiring remains
pending and this checkpoint does not qualify the production keyboard workflow.

The dormant viewport checkpoint renders only physical lines around the current
row and admits escaped data into cells. A separate consumed clipboard ticket
requires exact endpoint/epoch/snapshot/source/segment/stamp/row/expiry and text
at emission; it encodes a single OSC52 frame, has static I/O errors and does not
retry a partial write. No App prepares or emits a ticket yet. Long-line match
positioning, production admission, performance and actual private PTY/clipboard
emission proof remain required before enabling the workflow.

The initial App checkpoint adds Enter-focused input and explicit non-demo `y`
emission through the terminal owner's existing stdout, with a fresh source and
UI-admission check immediately before the consumed write. Local editing owns its
keys, original L2 server-search Enter still commits there, hidden/small/editor
states stop focused follow, and authoritative read denial hides retained cells.
The dormant blanket lint exemption is removed. This remains incomplete delivery:
long-line match positioning, optimized frame timing and actual generated native
Core/PTY journeys remain outstanding, including host and SSH limits.

Long-line navigation now selects the exact fuzzy occurrence, snaps horizontal
start to a grapheme boundary and positions wrapped matches by physical row.
Cached history back-navigation re-admits the displayed page under the current
view epoch before focus selection. Both 80/120 geometries have unit regression
coverage. A frozen a162d59 release TestBackend trial measured 100 frames over
10,000 retained 4096-byte rows at maximum 1389µs; this excludes native terminal I/O
and does not substitute for the pending generated Core/PTY journeys.

The generated Linux controller accepts pinned direct Rust/Core/fixture images,
checks source identity, isolates HOME/config/state/registries and uses an empty
runtime PATH. It reuses the reviewed #375 original-pidfd/birth/image witness and
retains failure evidence. Planned 80/120 journeys cover source labels, local query,
editor-copy refusal, stream/wrap, one encoded copy of admitted escaped data,
follow/pause, real snapshot-expiry refusal at 80 columns, terminal restoration and
captured-actor drain. Only a complete actual receipt qualifies those cases; the
controller source checkpoint grants none. Older frozen bfc0dc5e results will not
qualify current combined Core masking or other hosts/SSH/clipboard contents.

The first native trial stopped at gateway startup because the controller omitted
its generated workspace directory. No keyboard/clipboard credit follows. Preserve
that failed private root; create the new workspace before the next trial. This
changes only fixture setup, not the product or the pinned Core participant.

Final review of history resume requires `f`/`G` to request the newest page with
no cursor, matching the existing Go follow tick. The correction resets historical
cache/read epoch while retaining local display options. Local matching now uses
the same visible escape projection for query and row text. Copy emission follows
the completed geometry-aware frame, so an intervening minimum-size refusal or
failed draw cannot publish an earlier ticket. These changes have 202 workspace
checks and strict lint; their fresh native repeat remains pending.
