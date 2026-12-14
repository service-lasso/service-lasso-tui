# Issue 255 service section evidence

Implementation candidate: `a3108f08d3f2e6507fb78b07b5be6e988dcdbba2`.
Core: `929f6f89ef73cca9625dc9704a37b4bd569a4528`, isolated source-built
ordinary HTTP fixture; no native or release qualification.

The exact candidate binary was driven through all sixteen L2 service sections
using tmux at 120×36 and 80×24. The seeded `operator-e2e` service was stopped,
with health unknown. All section keys stayed visible, along with the shared
identity/state/description, breadcrumb and section ordering. Overview, Logs and
Config captures are retained here; the complete 32 ANSI/PNG capture set is owned
by issue 255 under the coordinator's `_verification/tui-255-shots` directory.
The images render captured ANSI colors. Token scans passed before retaining
frames. No execute was sent for this visual inspection.

`go vet ./...`, `go test ./...`, and `go build ./...` passed with Go 1.26.11.
The actual View matrix covers all service sections at both requested dimensions;
negative tests reject foreign same-ID detail/overview observations and L3 tasks
cannot enter the dedicated L2 renderers. Existing confirmation, custody and
managed terminal tests remain passing.

| Section | 80×24 | 120×36 |
| --- | --- | --- |
| Overview | ![](overview-80x24.png) | ![](overview-120x36.png) |
| Logs | ![](logs-80x24.png) | ![](logs-120x36.png) |
| Config | ![](config-80x24.png) | ![](config-120x36.png) |
