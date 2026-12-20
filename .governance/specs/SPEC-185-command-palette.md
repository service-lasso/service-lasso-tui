# SPEC-185: Read navigation command palette

Keyboard navigation clauses (KRT-002/KRT-009 or PAL-1/PAL-2) are refined and superseded where conflicting by active [SPEC-243 NAV-1..5](SPEC-243-level-navigation.md). Standalone global keys apply during tasks; use Ctrl+V quote or bracketed paste for literal reserved runes.

Issue #185, parent #159; extends SPEC-001 KRT-002 after #184.

- PAL-1: Ctrl+K or `:` opens a keyboard-only fuzzy subsequence list of real
  views and observed service IDs. Typing filters, arrows select, Enter opens
  the selected read destination, Esc cancels without changing the current view.
  Service jumps open details; service-scoped views require a selected service.
- PAL-2: the palette contains navigation only. It never creates an action draft,
  preview or execution request. Existing lifecycle availability, preview and
  confirmation remain mandatory. Literal editor/search input keeps `:` as text.
- PAL-3: targets are frozen when opening; labels and query are escaped and
  bounded at the terminal boundary. Empty results and narrow/short terminals
  remain usable. Help and footers advertise the implemented shortcut.
- PAL-4: reducer proofs cover both open keys, fuzzy matching, view/service jumps,
  cancellation, empty results and mutation suppression. Ordinary POSIX real-Core
  E2E opens the palette, selects a view and observes its actual GET.

The ordinary v2 terminal proof must establish initial terminal dimensions before
exec and provide an owned HOME/config/temp layout on POSIX, including macOS
Library/Application Support. Before navigation keys, the original bounded wait
requires an exact successful discovery GET and a visible healthy header state
(API CONNECTED, OBSERVED or LIVE, including coalesced discovery/services render);
a preflight service GET cannot satisfy readiness. A failed wait records a closed expectation name,
captured byte count and known discovery/services HTTP status counts without
terminal text, credentials or arbitrary request paths. Original deadlines and
owned-exit/transport cleanup requirements remain unchanged.
