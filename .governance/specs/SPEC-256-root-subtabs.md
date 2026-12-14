# SPEC-256 L1 peer subviews

Active; issue #256, parent #253. Refines SPEC-243 NAV-1/NAV-5.

SUB-1: At L1 Activity, `[` and `]` cycle Inbox, Queue and Audit, wrapping in either direction even when the current page is empty. At L1 Admin they cycle Security, MCP, Network, Installed, Routes, Telemetry, Secrets broker and Register. Root arrows/digits and L2/L3 scope retain their established meaning.

SUB-2: The L1 tab row shows the current root and peer with contextual bracket-key hints. Narrow layouts keep the current peer visible. Per-journey row and scroll restoration and exact read-ticket admission use the existing journey helpers.

SUB-3: Breadcrumbs contain navigation labels rather than row contents. Changing a nonservice peer clears the prior inspected row identity; retained data cannot appear as a different peer's selected row. Escape still returns to the originating L1 selection.

Proof: focused Update/View regression tests at 80x24 and 120x36, stale-ticket rejection, per-journey position restoration, full Go tests and build. These fixture proofs do not establish real-Core acceptance.
