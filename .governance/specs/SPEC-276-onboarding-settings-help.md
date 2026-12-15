# SPEC-276 Browser onboarding, settings and Help

Status: active. Owner: TUI #276, parent #263. Development only.

- ONB-1: Read only public GET `/api/runtime/security` policy.firstRunPending and
  GET `/api/setup/status` setupMode, or admitted v2 policy. Blank vault and pending
  acknowledgement are distinct states. An established publicly configured operator
  identity with credentialsAcknowledged=true and firstRunPending=false does not
  reopen first-run solely because Broker setupMode remains true: that signal can
  describe operational vault availability. Token presence in TUI never establishes
  this exception. firstRunPending always dominates. Never read credentials, reveal, bootstrap
  or acknowledge from TUI. Stale/failed reads do not establish completion.
- ONB-2: Full-screen notice polls and resumes only after current successful reads
  clear first-run gates under ONB-1. A setup URL must be a validated explicitly supplied Service
  Admin origin; Core's API URL/default port is not evidence of that origin. Missing
  authoritative projection is reported and tracked, without inventing a link.
- PREF-1: L1 comma and L1 Help enter a scoped presentation settings overlay:
  auto/dark/light/high-contrast, ASCII, cadence, future mouse preference. Escape
  restores underlying navigation. Save metadata only in the existing preferences
  owner, merge-preserving keysRevision and unknown members; expose save failure.
  Preserve explicit CLI/profile theme and CLI ASCII startup precedence.
- HELP-1: Help remains generated from current scoped registry and supports focused
  slash search. Search characters stay literal. Include routines for Stack start,
  Logs, Config, backup restore, catalog install, release registration and instances.
- PROOF-276: API/privacy/failure tests, scope/footer/help and preference merge tests,
  actual native full frames at 80x24 and 120x36, fresh exact hosted full gates,
  scratch Core browser-owned setup and automatic recovery with no credential
  material in evidence. Independent exact-head review precedes eligible squash.
