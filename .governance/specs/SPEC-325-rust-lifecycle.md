# SPEC-325 · Rust lifecycle transport

Active for #325 under the Rust operator shell (#324). This expands the
read-only Rust scope of SPEC-318 only for the three guarded lifecycle
requests below. Core owns all host control and operation state.

## LIFE-1 Review

For start, stop and restart of one selected service, bind the private plan
to the local client, trusted instance/workspace/actor/client context, current
lifecycle availability, action, service, revision, generation and model epoch.
Use the operator/v2 preview and surface its actual targets, effects, expiry and
exact confirmation phrase. Reject unavailable or inconsistent grants.
Never expose private binding IDs, credentials or arbitrary server diagnostics.

## LIFE-2 Submit

Require the original unexpired plan and byte-exact Core phrase. Revalidate
context around fresh availability and check expiry immediately before one
execution POST with a fresh idempotency key. Do not retry a submission.
A transport failure or invalid reply after dispatch leaves the outcome unknown.

## LIFE-3 Observe

Validate accepted operations and poll their authenticated operation route.
Bind each new observation to the original context, action, service, operation,
correlation and targets. Preserve terminal failures and unknown outcomes
distinct from success. Test actual HTTP requests with loopback fixtures,
including malformed, stale, denied, mismatched and ambiguous cases. Real Core
and interactive proof belongs to the integrated #324 build.
