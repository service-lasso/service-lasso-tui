# SPEC-326 · Observed Rust presentation

Active for #326. Extend SPEC-320 in the UI library. #324 owns transport
integration, active connection and terminal actions. No generated measurements.

## VIEW-1 · Compact Stack
Allow the host to reserve a log dock. Preserve absolute hit coordinates and
keyboard focus within the assigned rectangle. Show observed uptime and restart
counts by service ID when supplied, unknown separately from zero. Support
session favourites and ordering with selection preserved on refresh.

## VIEW-2 · Dashboard history
Show bounded observation histories for running, healthy and workspace activity
when space permits. Count each distinct observation once. Represent missing
samples explicitly. Keep current measurements and partial coverage visible.

## VIEW-3 · Graph
Show an interactive dependency topology in addition to the existing focused
relationships view. Preserve provider-to-consumer direction, state, cycles and
selection. Support pan, zoom, fit, keyboard and pointer selection and an
overview for larger graphs. Protect unavailable drill-through.

## VIEW-4 · Proof
Exercise offset and minimum-size rendering, keyboard and mouse operation,
unknown values, refresh and resize. Run locked workspace tests, strict lint,
formatting, build and Linux PTY. Live integration evidence belongs to #324.
