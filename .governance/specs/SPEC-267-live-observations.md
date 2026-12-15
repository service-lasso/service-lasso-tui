# SPEC-267 Live observations

Active; issue #267, Phase 1c of #263. Development only.

- LIVE-1: Visible service sections/logs refresh every 2 seconds, Stack every 5
  seconds (Space pauses), and remaining visible roots every 15 seconds. Hidden
  scopes issue no new reads. Existing managed terminal and log-follow owners stay
  independent. Read admission remains Core discovery controlled.
- LIVE-2: One request per scope at a time. Failed reads retain last-good data;
  retry delays are 1, 2, 4, 8, 15 seconds. Success resets backoff. Scope includes
  connection epoch/context, service, journey, filter and search. Late responses
  cannot overwrite a foreground request, navigation, profile or editor.
- LIVE-3: Headers show live cadence, stale receipt age, or offline retry delay.
  Background reads preserve input, row and scroll. Accumulated/paginated pages
  retain their displayed snapshot/cursors and observe page one independently,
  with an explicit retained-page age distinct from the fresh preview receipt;
  no rows or cursors cross snapshot identities. F5/Ctrl+R retain explicit refresh semantics.
- LIVE-4: Terminal operation readback triggers an admitted Stack observation and
  the existing exact affected-service refresh, without replaying mutation or
  changing durable operation custody, authority, or ticket identity.
- LIVE-5: Fake-clock tests prove cadence, hidden pause, deduplication, backoff,
  receipt age, scope isolation and recovery. Existing test/build/vet suites and
  ordinary three-platform and release-binary checks remain mandatory. Scratch
  Core evidence captures good/stale/offline/recovery in both terminal sizes.
