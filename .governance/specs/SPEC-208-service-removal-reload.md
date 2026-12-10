# SPEC-208 — Guarded service removal and reload

Issue #208, parent #159. Active. Uses Core's operator/v2 contracts from
[Core #2099](https://github.com/service-lasso/service-lasso/pull/2099) (safe
retain-data service removal) and
[Core #2101](https://github.com/service-lasso/service-lasso/pull/2101)
(`service_reload`). Windows removal fail-closed custody is Core #2102.

- **REM-1.** Read the authenticated, closed
  `GET /api/operator/v2/services/:id/removal-form`. Require the six fixed
  retention categories and a removal-only `expectedRevision`. Decode the
  availability reasons `service_running`, `service_protected`,
  `service_has_dependents`, `permission_denied`, `platform_unsupported` and
  `source_unavailable`. Reject unknown or private fields.
- **REM-2.** From the Stack or service detail screen, `d` opens the removal
  form for the selected service. When availability is false the TUI shows the
  Core reason, including the Windows `platform_unsupported` custody reason, and
  never creates a draft, preview or execute.
- **REM-3.** When available, `POST /services/:id/preview` sends exactly
  `actionId: "service_remove_retain_data"`, `definitionRevision`, the removal
  `expectedRevision`, and `input: { retainData: true }`. The preview review shows
  Core's targets and the removal effects it reports.
- **REM-4.** The operator must type the exact Core confirmation phrase. The
  phrase is never pre-filled or weakened; Esc declines without an execute.
  A confirmed removal sends exactly one
  `POST /services/:id/execute` with `actionId`, `planId`, `expectedRevision`,
  `idempotencyKey`, `confirmationId`, `confirmationResponse` and `confirm: true`.
- **REM-5.** Track the accepted removal only by its durable operation ID through
  `GET /api/operator/v2/operations/:id`. Failure and `unknown_after_crash`
  remain distinct from success. After a successful settle, refresh the Services
  projection instead of reading the removed service again.
- **REM-6.** Unit tests cover closed decoding, private/extra field rejection,
  the exact execute body, decline-without-execute, unavailable reasons,
  success-refresh, failure and unknown states. Real-Core E2E removes a
  disposable fixture on Linux/macOS and asserts the Windows refusal without an
  execute.

- **REL-1.** Read `service_reload` from the existing lifecycle availability.
  Core reports it supported only when the service declares `actions.reload`;
  availability is true only while the service is running. Accept a supported
  reload capability and its mutation binding instead of the former
  `unsupported_capability` placeholder.
- **REL-2.** `L` opens lifecycle with the Reload row selected. Preview sends only
  the lifecycle fields Core accepts and omits an unnecessary input object. The
  preview shows Core's `reload_runtime` effect and the declared target.
- **REL-3.** Execute uses the same exact confirmation phrase, single execute,
  idempotency and durable operation readback as the other lifecycle actions.
  The operation action ID is `service_reload`; it is not cancellable.
- **REL-4.** Unit tests cover the supported capability/binding, closed preview
  and operation decoding, private-field rejection and the exact preview/execute
  request fields. Real-Core E2E reloads a running fixture service and checks the
  declared action's marker.

- **E2E-208.** The real-Core `forms` journey performs reload and removal on
  Linux/macOS; on Windows it asserts the Core removal reason and sends no
  execute. The runner verifies the reload marker. Scripts use the supplied
  `--expected-core-revision` rather than a hard-coded Core pin so the pin can
  move to a develop SHA containing #2099 and #2101.
