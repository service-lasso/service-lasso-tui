# SPEC-268 Shared screen composition

Active under #268 / master #263; Phase 1b. Refines SPEC-007 SHELL-1..4 and
SPEC-188 THM-1..4 without changing key routing, polling, actor policy or mutation
contracts.

- SHELL-1: all operator screens compose shared header, level breadcrumb, complete
  current-level tabs, body and context/global footer through `internal/ui`.
  Viewports preserve selected rows, warnings, typed confirmation and custody.
- UI-1: reusable bounded panels, tables, key/value, badges, tabs, modal, toast,
  split and text input provide explicit loading/empty/stale/error/success states.
  State glyphs retain words and ASCII alternatives. Width breakpoints are 80,
  100, 120 and 160; below 80x24 show enlargement guidance.
- THM-1: dark default, auto terminal-background selection, light, high-contrast,
  NO_COLOR monochrome and --ascii; preserve metadata-only theme persistence and
  historical `default` configuration compatibility.
- ROW-1: Security grants, Config fields and Inbox render structured columns,
  preserving canonical row selection and all admitted availability information.
- PROOF-1: renderer state/size/theme fixtures, resize sweep, existing safety tests,
  go vet/test/build, distinct review and hosted platform/ConPTY/release-binary
  checks; actual scratch Core shipped-Stack captures at 120x36 and 80x24.

Footer/help/key rules belong to #266; the shell consumes their opaque generated
strings. Read cadences and read admission belong to the live-engine issue.
No release or production operation is authorized by this specification.

Fleet design clarification: the normal L1 Fleet presents the exact existing
Core-advertised action order as a list with a selected-action inspector, using
scope, effect, availability and existing L2 preview/confirmation entry point.
At >=120 columns panes are adjacent; at 80 columns the inspector stacks below
the list. Selection is presentation only and never dispatches a mutation.

Read-only runtime evidence found Core #2155: the all-17 shipped inventory can
return a Fleet availability failure before action rows. The shell must retain
an explicit unavailable state. A valid shipped @archive-only subset returns the
real four-action projection and proves populated Fleet rendering without
installing unrelated providers. This is independent from renderer fixtures.

Palette scope parity: rootless Activity and Admin peers remain L1 through the
palette, using one classifier for destination labels and actual target depth.
Service-addressed targets remain L2. Ordinary read-only palette proofs assert
GET-only selection and complete breadcrumb/bracket-peer presentation; Queue
and Register task proofs explicitly descend L1 → L2 → L3.
