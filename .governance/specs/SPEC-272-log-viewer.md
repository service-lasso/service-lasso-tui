# SPEC-272 Focused live Logs viewer

Active; issue #272, Phase 2c of #263. Development only.

- LOG-1: Logs enters a one-second live follow by default. Retain at most 10,000 admitted rows under the exact connection, service, run, stream and search scope. Append only where stable Core row identities and an overlapping window prove continuity. A disjoint/replaced window starts an explicitly labelled segment with a gap notice; repeated text never supplies identity. Core #2153 owns lossless forward continuation and explicit server reset receipts.
- LOG-2: Enter from L2 Logs focuses an L3 viewer. Local f, slash, n/N, w, T, s, g/G and y control follow, search matches, wrap, timestamps, stream, top/tail and OSC 52 copy. Escape restores L2 and its selection. Section and root keys remain local to their own levels. Focused search input owns printable characters.
- LOG-3: Render only admitted, sanitized Core rows. Mark stderr and ERROR/WARN severity, highlight every local search match, and retain useful stopped/empty/error states. Copy only the selected admitted redacted log line. Core source-search and stream changes retire the old tail scope and its receipts. Local query/count/match coordinates use the same sanitized visible text as rendering; preserve them on same-scope Escape/reopen and retire them across connection, actor, profile, service or source selections. Wrapped follow includes preceding rows while they fit the bounded physical viewport.
- LOG-4: Hidden overlays and search input pause the recurring follow owner. Late results cannot publish into a hidden or changed owner. Durable operation polling stays independent. Failed reads preserve permitted stale data and bounded retry ownership.
- LOG-5: Prove ring bounds, identity overlap/disjoint windows, repeated messages, scope changes, viewer key ownership, match navigation and clipboard output. Benchmark a 10,000-row viewport at <=16 ms per frame. Capture highlighted search in 120x36 and 80x24. Normal hosted and scratch Core proofs remain mandatory.

The current client requests 25 rows per newest-window read, within Core's maximum
50-row page. A burst exceeding that window can lack a provable overlap. The
viewer shows a gap and replaces its tail segment in that case. It cannot promise
lossless forward delivery until Core #2153 supplies a forward position or an
explicit reset receipt. Historical cursor pages retain their admitted snapshot
and remain visible separately from the live buffer.
