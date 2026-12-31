# SPEC-405 Trust API contract

Active / Development. Issue #405.

S1. Read Core v1 certificate and service responses, including `certFingerprint`.
When the v1 certificate endpoint is unavailable, use the bounded operator/v2
certificate endpoint; do not fall back on authorization or other errors.

S2. Approval requires explicit operator confirmation and must bind the shown
publisher identity to the operation. An endpoint that cannot enforce that
binding cannot safely be used for this operation. Display only a confirmed
result, never infer successful approval from an HTTP status alone. Preserve
Views focus and safe error handling.

S3. Exercise actual request/response contracts and failure paths using isolated
HTTP fixtures. Record the Core dependency if atomic identity binding is absent.
