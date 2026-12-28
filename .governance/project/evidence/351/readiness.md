# #351 · Ordinary Logs readiness observations

- Initial candidate 8853832db42c5cece1464e3b573db34962da5f58 was signed and
  immediately pushed. Its 13 focused fixture regressions passed.
- First fresh Linux trial in the issue worktree stopped before Core/UI execution:
  Go build metadata omitted VCS fields. Private retained evidence:
  `/var/tmp/tui351-ordinary/`; this is no behavior proof.
- Independent fresh TUI clone at that exact candidate with fresh Core clone,
  absent `dist` and fresh `npm ci`, pinned Core
  `5fae004d61127b7d7f369d9d27627dcb163950b5`, reached Forms Logs.
  It observed actual follow rows but failed the new focused-viewer readiness.
  The retained redacted composed frame proves the compact L2 footer omits the
  Enter action, as confirmed by `serviceFooterParts`/`serviceFooterLabel`.
  It does not establish the earlier hosted failure's cause.
  Forms result recorded exit 0 with forcedCleanup=true; it is failed evidence.
  Private retained evidence: `/var/tmp/tui351-ordinary-clone/` and its private log.
- The corrected fixture uses supported Help, which exposes the exact enabled
  owner binding and pauses follow. It requires the complete L2 service/Logs
  breadcrumb and View: logs. It closes Help and sends one Enter in one transport
  write, without a pump, retry, runtime change or relaxed product admission.
- Full hosted Node fixture command including the new controlled replay passed
  50/50 locally. Controlled replay preserves an earlier enabled action and row
  in historical bytes while current pending Help refuses the gesture; wrong
  owner/section/unavailable frames also refuse.
- Local tools: Node 24.21.0, Python 3.14.4. These differ from hosted Node 22/Python 3.12;
  hosted ordinary Windows/macOS and the exact changed Linux candidate remain
  distinct proof obligations. No release or GA claim.

Evidence custody: issue #351 delivery owner retains only its owned private
`/var/tmp/tui351-*` paths through integrated closure; remove after all required
postmerge checks and closure evidence are recorded. No foreign paths are owned.

Corrected Help route focused reducer proof: `go test ./internal/app -run
TestLogs351 -count=1` passes. It opens Help during a real reducer-owned follow
loading state, settles the exact hidden ticket, and verifies no additional read
and one Enter after Help. A failed nonretained observation does not advertise
Enter anywhere in Help. The initial test fixture map setup failure was corrected
before passing; this was test setup only.

Corrected exact candidate `4c8b1acbbf18fa4dbabb433f5342395f2ba57ecb`:
- Independent clone Go metadata recorded this exact revision and
  `vcs.modified=false`.
- Fresh pinned Core checkout `/var/tmp/tui351-core-help`, absent `dist` before
  source build, with fresh `npm ci --ignore-scripts --no-audit --no-fund`.
- `node scripts/run-local-e2e.mjs --core-dir /var/tmp/tui351-core-help
  --expected-core-revision 5fae004d61127b7d7f369d9d27627dcb163950b5 --suite all
  --output-dir /var/tmp/tui351-help-ordinary` exited 0; summary passed all 22
  stages, privacy verified. Ordinary source proof retains nativeQualified=false.
- Forms passed with exit 0, forcedCleanup=false. Logs witnesses include follow
  read/row, focused viewer, local matches, OSC52, stopped follow, retained
  selected row and server search filtering. Backend/admin relay credential
  removal, terminal services/runtime stop and terminal helper cleanup passed.
- Distinct reviewer cleared `4c8b1ac` after independently running controlled
  Node readiness and Go pending-follow tests. Relevant Go Logs reducer tests
  passed alongside the complete 50 Node fixture regressions.
- Private evidence `/var/tmp/tui351-help-ordinary/` and
  `/var/tmp/tui351-help-ordinary.log` remain in issue-owner custody pending
  integration and postmerge closure. Hosted gates remain independently required.
