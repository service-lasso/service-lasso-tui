# Field admission reference proof

The committed 33 vectors in
`rust/crates/lasso-core/tests/fixtures/config-fields-go.json` were observed through
the unchanged Go `OperatorConfigForm` HTTP decoder and `ValidateOperations` on
TUI source 364d6728d4504dabd0fe4d33e9547267fac2896d. A temporary loopback server
served one field inside the real operator/v2 config-form envelope. The helper
created no Core service, invoked no mutation HTTP route and wrote no user state.
This is conformance evidence, not proof of executed configuration changes.

`field-reference.go.txt` retains the exact reference helper; it is not Go product
code and is not part of the Rust build. To reproduce from the indicated source,
create an owned temporary hidden directory inside the checkout (the internal Go
import must stay within its owning module), copy the helper to its main.go,
pipe the fixture's cases array into `go run ./<owned-directory>`, compare the
returned accepted/set/unset booleans, then remove only that temporary directory.
Do not substitute another source revision silently. Rust tests consume the
committed reference vectors and need no Go runtime.

Coverage: all field value/constraint kinds; readonly and denied values; scalar
selector allowlists; integral spellings; update/clock/day policies; malformed,
missing, duplicate and extra fields; catalog entry value shapes. Catalog handles,
complete forms, grants, dispatch, UI and durable postconditions remain later
#374 stages and cannot be inferred from these vectors.

## Complete form and edit roster checkpoint

`config-forms-go.json` contains 80 additional observations through the unchanged
Go client on the same source revision. `form-reference.go.txt` retains the exact
helper. Forms cover file/template/root catalogs, explicit null versus missing
handles, matching field/value/revision constraints, globally unique handles,
readonly/denied catalogs, entry-specific target/source pairing and separate
insertion authority. Batches cover set/add/remove, duplicate/conflicting edits,
ordered capacity, removal followed by insertion and empty/denied requests.
50 complete forms and 16 batches were accepted by the reference.

Rust additionally tests immutable service/revision/epoch custody against fresh
forms, withdrawn source grants, wrong-service envelopes, request/response bounds,
map-only records and extra operation fields. These tests do not dispatch HTTP
mutations or qualify UI/durable effects. Private batch body projection is explicit;
forms and batches provide neither Debug nor Serialize.

## Setup and retain-data removal checkpoint

`service-forms-go.json` contains 37 unchanged-Go HTTP form observations (14
accepted forms, 10 selected actions) from the same exact source revision. The
retained helper `service-reference.go.txt` invokes `OperatorSetupForm`,
`OperatorSetupInputValid` and `OperatorRemovalForm`; it never previews or
executes a mutation. Cases cover empty declared setup inputs, rerun/status
policies, duplicate steps, missing/null/denied conditional grants, force/manual
selection and the closed six removal categories. Rust tests retain original
service/definition/selected grant and removal generation through fresh admission.
Removal input can only project `retainData: true`; arbitrary setup values and
forced data removal have no API in these staged models.

## Original decimal spelling

The field reference corpus now has 40 cases. Seven additional unchanged-Go
observations distinguish decimal magnitudes just beyond the safe-number bound
from values that round onto it, including negative/exponent spellings and
response constraint values. Staged Rust raw decoders validate numeric spelling
before serde converts it to a binary float. This closes an observed admission
mismatch in staged code; no released behavior or product route changed.

## Declared payload schema checkpoint

`payload-schemas-go.json` contains 48 observations through the actual unchanged
Go ActionForm HTTP decoder and source-owned schema methods: 23 admitted schemas,
7 complete payloads and 9 reference overlays. `payload-reference.go.txt` retains
the exact helper. Coverage includes preordered topology, orphan/cycle refusals,
nullable/optional distinctions, numeric structural enum equality, ordered types,
closed constraints and per-subtree requirements. Rust separately checks depth-8
and 64-property boundaries, private control characters without display projection,
duplicate/reserved JSON keys, invalid surrogates and request/response bounds.

The schema carries no service, actor, reference grant or execution permission.
A reference overlay admission is not a reference grant; the future action-form
binding must independently admit the exact fetched reference and policy. No
mutation HTTP route or UI action is exposed by this checkpoint.

## Action form and selected input checkpoint

`action-forms-go.json` contains 32 further unchanged-Go ActionForm HTTP decoder
and `OperatorDeclaredInputValid` observations: 15 admitted forms and 5 selected
inputs. `action-reference.go.txt` retains the helper. Exact action-local issued
references, mixed/required/inline policy, closed permission profiles/scopes,
cross-action global token uniqueness, null/denied grants and malformed schemas
are included. Rust additionally invalidates selected input after source revision,
used reference, declared permission/profile, payload policy or schema changes;
private literal controls survive only the explicit request projection.

A loopback test calls the four actual Rust Client form read methods and asserts
exact GET routes plus authenticated recipient headers, using the same admitted
reference shapes. Invalid service identifiers are refused before network work.
This is form-read qualification only: no UI or preview/execute HTTP write is
exposed and no durable effect is claimed.

The payload-schema corpus was rerun with two long-decimal cases against exact
TUI b3417c175ef28fb961f21e1c7fe0c9ed8749fb63; its Go API implementation is
unchanged from 364d672. All 50 cases retain actual Go observations. Independent
review and a real red test showed default serde float parsing changed raw
0.4162317740033691008545398 by one ULP and refused a numerically equal enum.
The explicit private projection and enum admission regressions now require
float_roundtrip. Red evidence: /tmp/sl-tui374-float-red.log.

## Runtime and recovery read checkpoint

`fleet-go.json` contains 29 observations through unchanged Go FleetAvailability/
Recovery HTTP readers on TUI d02b39eb2a4780918def5bbb329db41eba44cbaf (Go API
source unchanged by #374). Seven are admitted. `fleet-reference.go.txt` retains
the exact helper. It covers default/extended authority, startup shape, unique
known scopes and binding names, conditional grant agreement and redacted doctor
history coherence. Rust transport tests assert exact authenticated GET routes.
Actual Core reader/probe proof is separate, and no fleet execution/UI claim is
made by these models.

## Configuration history and restore checkpoint

`history-go.json` records 45 actual observations (5 admitted) through unchanged
Go backup/diff/drift readers at TUI25f7e699. `history-reference.go.txt` is the exact
loopback helper. It includes closed/null/positional shapes, service/backup binding,
revision/hash/time/text bounds, duplicate rows and drift count coherence.
Five independent consuming-restore transport tests additionally assert exact
authenticated requests, wrong phrase/source drift no dispatch, malformed plan
refusal, unknown dispatch custody and fresh hash mismatch without retry.
The actual combined Core candidate proof is retained in
`_verification/tui374/history-client-2412.mjs` and its external log; no UI adoption
is inferred. Prior-reader comparison uses only native editor/history/restore
writes, preserving the separate scalar-ledger support boundary.

## Public scalar YAML projection checkpoint

`projection-go.json` records60 actual observations (30 admitted) through unchanged
Go configProjectionYAML/configProjectionOperations at TUI81fc0e35. The exact
projection-reference.go.txt helper is injected only by a go-test filesystem
overlay; no Go file is created or changed in the repository. It covers literal
tags/quotes, null/unset, closed exact keys, duplicate/alias/value-anchor refusal,
flat string arrays, integer encodings, safe numeric bounds and timestamp/float
refusal. Root/key anchors and collection tags retain the harmless reference
behavior without introducing alias evaluation. YAML parsing uses the low-level
yaml-rust2 event API (locked0.13.2, encoding feature disabled), bounds the event
stream and never constructs unknown node types.

The corpus retains an actual Go boundary defect rather than concealing it: valid
source integers±9007199254740991 emit scientific float YAML which its own parser
refuses. The existing Go roundtrip test uses invalid empty integer constraints
and therefore excludes that field. Rust emission normalizes admitted integer
values to integer YAML and preserves both safe boundaries; parsing still matches
the actual Go refusal of floating YAML. No external process or UI execution is
qualified by this model checkpoint.

## Source-bound Graph metadata checkpoint

`meta-go.json` records24 unchanged-Go OperatorMeta observations (7 admitted),
including null layout, coordinate limits and integral decimal/exponent spellings,
closed properties and redacted unavailable state. `meta-reference.go.txt` is the
exact loopback reader helper. Consuming metadata plans additionally bind the
original definition/generation/epoch, metadata revision and four-part context;
raw decoded projections cannot become a mutation selection without an actual
client read. Tests cover generation/revision/discovery drift, exact one-patch
body, uncertain response and known receipt preservation on readback failure.

Actual native Core #2429 proof runs the Rust Client and unchanged Go API client
with explicit private child environment. The Go helper is retained in
meta-native-reference.go.txt and injected through a go-test overlay; no Go
product files change. Rust writes favorite/layout, Go reads those values,
Observer writes are denied, and Go updates/clears layout with fresh readback.
Native Graph UI and session-pin independence remain a separate next proof.
