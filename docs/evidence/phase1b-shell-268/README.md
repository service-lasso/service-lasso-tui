# Phase 1b shared shell — issue #268

Runtime source: `73c5093d302cf87e6ade9f53cb355bf44a4e7169`, based on
`develop` `0fdaf880943ad551b3b93437b946bb9a76ad456e`. The binary was built
from a clean full Git clone with Go 1.26.11 and `-buildvcs=true`;
`vcs.modified=false`. The source-built scratch Core was
`929f6f89ef73cca9625dc9704a37b4bd569a4528`, using Node 22.23.2.

[Capture manifest](capture-manifest.json) binds all 36 original PNGs to the exact
binary hash and Core artifact hash. The entire viewport was captured by tmux
and rendered at its actual cell dimensions; no header or footer was cropped.
The [contact sheet](contact-sheet.png) is a convenience index, with native-size
PNGs below. All frames were settled, every global footer remains last, and the
NO_COLOR panes contain no ANSI. The capture controller stopped explicitly:
Core and port closed, credentials removed, no timeout or forced termination.

Stack includes all 17 shipped manifests, including all 12 canonical `@` defaults.
The inventory is observed without installing unrelated providers or claiming
that stopped/unprepared services run. The full inventory exposes the separate
[Core Fleet availability defect #2155](https://github.com/service-lasso/service-lasso/issues/2155),
retained as an actual unavailable screenshot. A valid shipped `@archive` subset
supplies the populated Fleet list/inspector proof. The confirmation uses the
existing owned dependency-pair fixture after install/config preparation, previews
Start all, then declines; **no execute request or service start occurred** in
this capture run. Inbox/Queue contain explicitly owned seed rows.

Normal color runs used `env -u NO_COLOR TERM=xterm-256color COLORTERM=truecolor`.
The mono run used `NO_COLOR=1 --theme light`, without unsetting NO_COLOR, proving
its precedence. The ASCII run used `--ascii`.

The source checks cover loading, empty, stale, error and success at both sizes,
raw ANSI dark/light/high-contrast/mono task goldens, the 60×20–220×60 resize
sweep, selected row/sort identity, complete context/global footers, custody and
editor priority, named Fleet results, finite Help scrolling, palette peer scope,
and complete compact pinned-release confirmation. Exact hosted CI, ordinary
Linux/macOS/Windows ConPTY and release-binary results are recorded on
[PR #287](https://github.com/service-lasso/service-lasso-tui/pull/287).

| View | 120×36 | 80×24 |
| --- | --- | --- |
| Stack | [PNG](screens/stack-120x36.png) | [PNG](screens/stack-80x24.png) |
| Fleet: valid shipped subset | [PNG](screens/fleet-valid-shipped-subset-120x36.png) | [PNG](screens/fleet-valid-shipped-subset-80x24.png) |
| Fleet: all shipped unavailable | [PNG](screens/fleet-all-shipped-unavailable-120x36.png) | [PNG](screens/fleet-all-shipped-unavailable-80x24.png) |
| Activity Inbox | [PNG](screens/activity-inbox-120x36.png) | [PNG](screens/activity-inbox-80x24.png) |
| Activity Queue | [PNG](screens/activity-queue-120x36.png) | [PNG](screens/activity-queue-80x24.png) |
| Activity Audit | [PNG](screens/activity-audit-120x36.png) | [PNG](screens/activity-audit-80x24.png) |
| Catalog | [PNG](screens/catalog-120x36.png) | [PNG](screens/catalog-80x24.png) |
| Admin Security | [PNG](screens/admin-security-120x36.png) | [PNG](screens/admin-security-80x24.png) |
| Admin Routes | [PNG](screens/admin-routes-120x36.png) | [PNG](screens/admin-routes-80x24.png) |
| Instances | [PNG](screens/instances-120x36.png) | [PNG](screens/instances-80x24.png) |
| Service Overview | [PNG](screens/service-overview-120x36.png) | [PNG](screens/service-overview-80x24.png) |
| Service Logs | [PNG](screens/service-logs-120x36.png) | [PNG](screens/service-logs-80x24.png) |
| Service Config | [PNG](screens/service-config-120x36.png) | [PNG](screens/service-config-80x24.png) |
| Typed confirmation | [PNG](screens/confirmation-modal-120x36.png) | [PNG](screens/confirmation-modal-80x24.png) |
| Help | [PNG](screens/help-120x36.png) | [PNG](screens/help-80x24.png) |
| Stack light | [PNG](screens/stack-light-120x36.png) | [PNG](screens/stack-light-80x24.png) |
| Stack NO_COLOR | [PNG](screens/stack-mono-120x36.png) | [PNG](screens/stack-mono-80x24.png) |
| Stack ASCII | [PNG](screens/stack-ascii-120x36.png) | [PNG](screens/stack-ascii-80x24.png) |

## Comparison

![Stack, real shipped inventory](screens/stack-120x36.png)

![Fleet, real Core list and inspector](screens/fleet-valid-shipped-subset-120x36.png)

![Compact Fleet](screens/fleet-valid-shipped-subset-80x24.png)

![Compact Config, context controls above globals](screens/service-config-80x24.png)
