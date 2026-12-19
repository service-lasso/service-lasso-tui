# SPEC-327 · Live Rust connection boundary

Active for #327. The host integration and interactive setup belong to #324.
Keep the shipped Go client and explicit fixture mode independent.

## CONN-1 Target and authentication

Resolve Rust flags before SERVICE_LASSO_API_URL and SERVICE_LASSO_API_TOKEN_ENV,
then the loopback and credential variable defaults. Accept --connect or --setup
to request interactive connection. Never read live settings in explicit demo.
Validate variable names, allow only numeric HTTP loopback addresses with ports,
reject proxy and redirect credential forwarding, reject invalid supplied tokens.
Support a separate credential-free local client for Core's authenticated local
actor. Never retry a failed credential as a different identity.

## CONN-2 Negotiation and identity

Use one bounded worker deadline for operator/v2 discovery with Go-compatible
metadata, mutation and queue negotiation, then durable v1 reconciliation context.
Admit only a supported overview journey and available inventory capability.
Validate the limits, identifiers, capability and permission contracts and four
opaque bindings. Keep bindings private, comparable and redacted. Discovery
does not authorize an individual service mutation.

## CONN-3 Errors and proof

Return closed errors and actionable guidance without body, credential or
binding disclosure. Prove local and token request headers, denied, malformed,
mismatched and oversized replies, environment precedence and demo isolation.
Test against the running local listeners using reads only. Report real runtime
results separately from controlled tests. Do not change runtime configuration.
