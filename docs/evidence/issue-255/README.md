# Issue 255 service section evidence

Implementation candidate: `a3108f08d3f2e6507fb78b07b5be6e988dcdbba2`.
Core: `929f6f89ef73cca9625dc9704a37b4bd569a4528`, isolated source-built
ordinary HTTP fixture; no native or release qualification.

The exact candidate binary was driven through all sixteen L2 service sections
using tmux at 120×36 and 80×24. The seeded `operator-e2e` service was stopped,
with health unknown. All section keys stayed visible, along with the shared
identity/state/description, breadcrumb and section ordering. Overview, Logs and
Config captures are attached to the pull request; the complete 32 ANSI/PNG capture set is owned
by issue 255 under the coordinator's `_verification/tui-255-shots` directory.
The images render captured ANSI colors. Token scans passed before retaining
frames. No execute was sent for this visual inspection.

`go vet ./...`, `go test ./...`, and `go build ./...` passed with Go 1.26.11.
The actual View matrix covers all service sections at both requested dimensions;
negative tests reject foreign same-ID detail/overview observations and L3 tasks
cannot enter the dedicated L2 renderers. Existing confirmation, custody and
managed terminal tests remain passing.

PNG assets and raw ANSI frames remain outside Git.

The first hosted run retained a failing terminal-driver title assertion against
the old display-name-first header. The driver now anchors the selected service
identity in the new SERVICE header while preserving the fresh GET, breadcrumb
and all terminal/custody assertions. Source labels retain underscores verbatim;
reported stopped process state remains STOPPED when health is unhealthy.
