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
