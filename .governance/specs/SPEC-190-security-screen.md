# SPEC-190 Security screen

TUI #190 tracks six separate Admin parity screens. This specification covers
Security only and depends on Core's read-only Security projection.

- SEC-1. Read the authenticated, bounded `GET /api/operator/v2/security`
  projection. Check the closed policy, current actor, group, permission and
  identity provider row shapes. Show Core's policy flags, effective permissions,
  group recovery requirement, permission markers and provider kind. Never use
  provider claims, credentials, identity URLs or raw runtime errors.
- SEC-2. Open Security from keyboard navigation. Use the existing snapshot
  identity, cursor and expiry rules. Support loading, genuine empty, stale,
  permission denied, offline, unavailable and invalid response states. An
  older Core without the route stays unavailable. Keep the existing operator/v2
  discovery contract unchanged. Preserve the same navigation at 120×32 and
  80×24.
- SEC-3. Unit tests cover the closed wire rows, rendering, keyboard paging,
  expiry and safe failure messages. Actual Core E2E exercises Security on Linux,
  macOS and Windows ConPTY against the exact landed backend revision, observing
  real policy and grant rows, a subsequent page and safe denial without
  retaining credentials or private material.

Security is read-only. Core owns authentication, authorization and policy.
