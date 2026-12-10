# SPEC-192 — Secrets Broker, catalog install and instance picker

Issue #192, parent #159. Active. Uses Core's operator/v2 projections from
[Core #2098](https://github.com/service-lasso/service-lasso/pull/2098).

- **BRK-1.** Read the authenticated, bounded `GET /api/operator/v2/secrets-broker`
  projection. Check the closed `rowId`, `provider`, `namespace`, `ref`, `status`
  and `serviceIds` row shape. Render references grouped by provider and
  namespace with the consuming workspace services. Never request, resolve,
  store or render a secret value, hash or prefix. The screen is read-only.
- **BRK-2.** Apply the existing snapshot identity, cursor, expiry and failure
  behavior. Render loading, genuine empty, stale, permission denied, offline
  and unavailable states distinctly. An older Core without the route stays
  unavailable.

- **CAT-1.** Read the authenticated, bounded `GET /api/operator/v2/catalog`
  projection and show each approved package's display name, category and
  installed registration state. Installed does not imply a running service.
- **CAT-2.** Start an install from the selected package. Read
  `GET /catalog/:packageId/install/availability`, then create a bound, expiring
  install plan with `POST /catalog/:packageId/install/preview`. The review
  discloses the release, source repository, target service, archive SHA-256,
  expiry and the exact confirmation phrase. Declining sends no execute.
- **CAT-3.** After the operator types the exact confirmation phrase, submit
  exactly one `POST /catalog/:packageId/install/execute` with `planId`,
  `expectedRevision`, an idempotency key, `confirmationId` and
  `confirmationResponse`. Core owns the operation. Track it by its exact ID
  through `GET /api/operator/v2/operations/:id` without replay, and refresh the
  Catalog and Installed projections after it settles. Failure and
  unknown-after-dispatch stay distinct from success.
- **CAT-4.** Unit tests cover the closed DTOs, private-field rejection,
  paging, canonical errors, rendering, empty/denied/unavailable states,
  decline-without-execute, successful confirmed execution and failure.

- **INS-1.** Read the authenticated, bounded `GET /api/operator/v2/instances`
  projection. Show every row's name, stable ID, status and last-seen time.
- **INS-2.** A row with a non-null loopback `baseUrl` is selectable only when an
  already-configured connection profile has the same normalised scheme, host and
  port. The switch uses that profile's own credential; the current profile's
  credential is never copied to another origin. If no configured profile matches,
  the switch is refused with a typed error and the row stays visible but not
  selectable with the reason "no configured connection profile for this instance
  (add one to the connections file)". Rows with a null `baseUrl` stay visible but
  are not selectable; the reason is shown. The switch never persists a token or
  writes the instance origin into a profile file. Clearing the current
  operator/v2 context and operation record follows the existing profile-switch
  rules.

- **E2E-192.** The real-Core `admin` E2E journey visits Secrets Broker, Catalog
  and Instances, asserting rendered rows or a real source-unavailable state and
  that no private fixture canary reaches the terminal. It does not perform a
  network catalog install because the Core fixture exposes no local catalog
  archive source.
