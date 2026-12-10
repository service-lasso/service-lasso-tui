# SPEC-190 Read-only Admin screens

TUI #190 covers Security, MCP, Network, Installed and Routes via Core's Admin
projections from Core PR #2096, plus Telemetry from Core PR #2097.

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

- TEL-1. Read the authenticated, bounded `GET /api/operator/v2/telemetry`
  projection from Core PR #2097. Check the closed exporter, API summary,
  status-class and latency-bucket row shapes. Render exporter and
  continuous-export status, retained/dropped/observed counters, and the status
  and latency buckets. Never use collector endpoints, header values, request or
  trace identifiers, route strings, attributes or raw errors.
- TEL-2. Apply SEC-2 navigation, paging and failure behavior to Telemetry. An
  older Core without the route stays unavailable.
- TEL-3. Unit tests cover the closed wire rows, rendering, keyboard paging,
  expiry and safe failure messages. The source-built `admin` E2E suite
  navigates Telemetry at 120×32 and 80×24 against the exact landed Core
  revision, observes real exporter, summary, status and latency rows, and
  checks that no private telemetry material enters the terminal.

- ADM-1. Read the bounded `GET /api/operator/v2/{mcp,network,installed,routes}`
  projections. Render Core's MCP status and capability inventory, endpoint
  allocation, discovered service lifecycle, and effective route metadata.
  Preserve nullable values and route intent. An empty result requires a
  successful complete Core snapshot with zero rows.
- ADM-2. Apply SEC-2 navigation, paging and failure behavior to all five screens.
  Render only the public projection fields. Keep credentials, private endpoint
  configuration, identity claims and error payloads out of the terminal.
- ADM-3. The source-built `admin` E2E suite navigates all five screens and
  requires real Core reads and visible projection rows at 120×32 and 80×24.
  Check that terminal output contains neither the fixture credential nor the
  private identity and service canaries. Include the mode in `all` on Linux,
  macOS and Windows ConPTY.
