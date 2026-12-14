# SPEC-254 Focused task input

Active; issue #254, parent #253 Phase 0 B1. Refines SPEC-243 NAV-3/4.

INPUT-1: Focused editable task fields own printable input including q, ? and :,
without opening Help/palette or quitting. Covers Config/Setup/declared payload,
log search, Register, queue defer RFC3339, typed confirmations, catalog and
configuration restore. Connect/login already dispatch text locally and keeps
that behavior. Esc returns through the existing task exit; Ctrl+C quits.
Ctrl+K is consumed by the focused task (currently no editor-local binding).
Ctrl+V quoting and paste remain supported as additional input paths.

INPUT-2: Outside text focus host q/?/:/Ctrl+K retain their navigation behavior.
With a dirty unsent draft q opens “Discard draft and quit? y/N”; only unmodified
y confirms, N/other keys cancel without executing or writing. Sent/retired
request and storage custody are retained and never discarded by this review.

INPUT-3: Confirmed writable managed-terminal input precedes host commands while
Help/palette retain overlay ownership. Read-only mode retains host globals and
sends no input; confirmed input mode retains its Core authorization. Ctrl+C and Esc retain handler ownership.

Proof: exact reducer key regression tests, focused/full Go tests, vet and build.
Local tests are fixture evidence; hosted checks and real-Core proof are separate.

## Local candidate evidence

Go 1.26.11 Linux fixture proof: `go test ./internal/app` passed, including
reducer text insertion for eight focused task field types, unfocused draft quit
review/cancel, retained custody, connect credential/target input, and managed
terminal read-only/confirmed-input routing. Existing exact phrase execution and
Ctrl+V/NUL/paste regression tests pass with the revised unquoted text contract.

Review refinement: read-only managed terminal retains host globals; only
confirmed writable terminal input precedes host dispatch, and Help/palette keep
overlay ownership. Global hints follow focus in generic and specialized task
views. Quit review uses the bounded shell with local modal hints. Ordinary
Ctrl+C quits even when generic Ctrl+V quoting is armed. The established explicit
declared-payload quote path deliberately admits literal C0 controls (including
Ctrl+C) as payload data; its existing exact byte and safe-render tests remain.
