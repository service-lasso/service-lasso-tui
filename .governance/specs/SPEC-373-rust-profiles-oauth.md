# Active · #373 · Rust stored profiles and remote authenticated sessions

PROFILE-1: Read the existing metadata-only connection JSON (defaultProfile,
profiles with url, tokenEnv, authMode, scopes, theme, serviceAdminOrigin).
Use flags > SERVICE_LASSO_API_* environment > selected profile > loopback defaults.
Match Go's 1 MiB file, 32-profile and bounded JSON admission, accepting untouched
extension metadata and colon profile names. Credential references are literal
process-environment keys (bounded, no NUL/equals), not shell identifiers; the
prior invalid-reference privacy fixture therefore uses an actually invalid
`raw-private=secret`, with the refusal assertion preserved. Bound identifiers; reject malformed/duplicate JSON and
invalid admission before looking up any credential. Never alter existing files.
Retain profile-specific credentials and deterministic switching; each switch
retires the preceding session and all pending state before a fresh Core handshake.

AUTH-1: Match Go local-admin and explicit oauth-bearer modes. Remote targets
require HTTPS and explicit OAuth bearer plus service-lasso:read; loopback local
access remains supported. Refuse userinfo/query/fragment, insecure remote HTTP,
implicit remote admin, missing scope and redirects before transmitting credentials.
Use standard native TLS roots, hostname and chain verification, never a TLS bypass.
All reads and writes use the selected header mode, including Catalog/lifecycle.
Server entitlements remain authoritative; profile scopes grant nothing themselves.

SESSION-1: Existing Go policy is metadata-only profiles and environment/masked
in-memory credentials. Parent explicitly confirmed this shared contract: no disk
credential storage or invented issuer flow. F6 opens fresh setup; F7 selects
local/token and F4 explicitly selects OAuth, profile switching is explicit, and logout retires local session
credentials, pending requests and operation drafts before fresh login. Do not
claim issuer revocation. A credential rejection never falls back to another mode.
After retirement, later requests cannot carry the preceding credentials; pending
responses cannot populate the replacement session. Switching cannot replay a
mutation; protect an in-flight/uncertain mutation until its original custody settles.

PROOF-1: Unit/contract tests for resolution, wrong/absent profile, target admission
before credential read, per-origin header isolation, redirects/TLS refusal,
retirement and fresh authentication. Native executable Linux PTY with isolated
HTTP/TLS fixtures exercises profiles, OAuth, switching, safe errors, logout and
reauthentication; include positive and negative certificate cases using only
process-local generated trust. Run workspace fmt, Clippy, tests/build, hosted
platform gates and matching postmerge proof. No live user state, host trust change,
credential migration, registry write, deployment or release.

PROOF-2: Preserve the existing Rust local terminal regression suite and help close
row. Add native tests rather than narrowing those assertions. Interactive OAuth
mode changes and logout disable implicit environment reuse; reauthentication
preserves the chosen mode using metadata-only copies that cannot clone a token.
