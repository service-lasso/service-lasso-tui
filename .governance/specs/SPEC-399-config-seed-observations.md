# SPEC-399 · Configuration history seed attribution

Active / Development. Issue #399; ordinary Windows job161402514360 failed
inside seed backup setup. Root cause remains unknown.

## S1 · Closed exact steps
Record each original seed operation: configuration GET, content extraction,
JSON parse, manifest update, serialization, PUT, acceptance validation, backup
GET, revision selection and revision ID extraction. Append observation to the
existing checks before execution so partial failures survive. Expose only fixed
step/method labels, success/failure, finite response categories and valid numeric
HTTP status. Never emit URLs, exception text/body, credentials or config values.

## S2 · Preserve behavior
Keep the original request order, one PUT, unchanged payload, timeout and acceptance.
Bare re-raise the original exception object; no retry or diagnostic request.
Return original content, backup listing and revision ID for existing downstream
checks. Runtime code is out of scope.

## S3 · Proof and delivery
Controlled tests cover initial GET, PUT, later GET failures, transport/JSON/shape
failures, original exception identity, success request order and private canaries.
Run ordinary script validation and retain hosted Windows evidence separately.
Distinct review and eligible develop merge precede postmerge verification.
