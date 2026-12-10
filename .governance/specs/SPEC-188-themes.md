# SPEC-188: themes and high contrast (issue #188)

Active additive scope for SPEC-001 operator experience. It changes presentation
only. It must not change layout, keyboard semantics, read admission, mutation
safety, readback, redaction or retained-operation behaviour.

## THM-1: selectable themes

The operator TUI provides three themes: `default` (the existing dark palette),
`light`, and `high-contrast`. Selection is resolved from the first non-empty
source in this order:

1. `--theme <default|light|high-contrast>`;
2. the selected profile's metadata-only `theme` key;
3. the connection file's top-level metadata-only `theme` key;
4. `default`.

An invalid value fails launch with a clear configuration error before any
runtime read or mutation. Theme keys are presentation metadata; no credential,
token value, URL authority or secret may be stored or inferred from them.

## THM-2: persistence and privacy

An explicit `--theme` with a connection file updates that file's selected
profile key, or the top-level key when the profile is not stored. Persistence
preserves every other key, retains existing file permissions, creates new files
with private `0600` permissions, and never writes or reads a token value. The
connection file remains metadata-only and is not a credential store.

## THM-3: semantic presentation only

Every application colour and style resolves through the active theme palette.
Words, state labels, selection markers, tab labels, pager hints and recovery
keys stay identical across themes. Only foreground/background colours and
attributes such as bold or underline change. The managed terminal passthrough
keeps the attached program's own ANSI colours because that is data, not TUI
chrome.

`NO_COLOR` wins over every theme and produces unstyled output. High contrast
uses pure black and white, bold focus/selection, and full-brightness meaningful
content; it must not use dim or grey text for meaningful labels.

## THM-4: proof

Unit tests cover theme parsing and invalid-value errors, selection precedence,
`NO_COLOR` override, and persistence round-trips without credentials or
permission broadening. Golden tests render a representative operator screen at
120x32 and 80x24 for every theme and prove identical ANSI-stripped text plus
different styling. Build, vet, Go tests and the `scripts/*.test.mjs` Node suite
must pass.
