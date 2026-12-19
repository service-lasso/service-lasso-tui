# SPEC-313 · Rust inventory reader

Active for #313, the independent read-only client dependency of #312.
The shipped Go client and release outputs stay unchanged.

- **RCORE-1** Accept an explicit HTTP numeric loopback socket address and
  a nonempty local-admin credential. Use only GET on the Core operator/v2
  services endpoint with the local-admin header, filter all, limit 25 and
  the server-issued cursor. Avoid redirects, proxy discovery and token storage
  outside the client lifetime. Bound connection, body, page count and total time.
- **RCORE-2** Publish a complete snapshot in runtime order, preserving the
  independent status dimensions, optional counts, identity, generation,
  epoch, revision and capabilities. Reject malformed or unexpected envelopes,
  duplicate rows, repeated cursors, expired, mixed or truncated snapshots.
  Match the inventory contract in internal/api/operator_{client,types,validation,codec}.go.
- **RCORE-3** Return typed, public failure categories. Never propagate the URL,
  token, response body, header values or underlying parser/transport detail
  through errors. Reject controls in display fields.
- **PROOF-313** Run Rust formatting, strict lint, tests and build. Exercise
  success and failure through a loopback HTTP fixture, including cross-page
  consistency, credential handling, redirects and redaction. Fixture evidence
  is distinct from installed Core or platform release qualification.
