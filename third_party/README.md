# Terminal dependency compatibility

Phase 1b (#268) uses `github.com/charmbracelet/bubbles v0.21.0` (textinput;
key is shared with #266) and `github.com/charmbracelet/x/exp/teatest
v0.0.0-20261214232227-a94a56672b25`. Both import the v1
`github.com/charmbracelet/bubbletea` API and resolve through this repository's
`replace` to `third_party/bubbletea`, the retained v1.3.x ownership-aware fork.
No v2 Bubble Tea migration or replacement of the fork is part of this change.
The renderer/golden suite runs through this exact module graph on Go 1.26.11.

The application replaces `github.com/charmbracelet/bubbletea v1.3.10` with
`./bubbletea` (the maintained terminal-input fork).

Phase 1a (#266) uses `github.com/charmbracelet/bubbles v0.21.0`, whose `key`
package is compatible with Bubble Tea v1 KeyMsg and the existing Go 1.26.11
toolchain. It does not introduce Tea v2. Local test/build and platform CI verify
the fork together with the dependency; textinput/viewport remain available to
the Phase 1 shell/component work.
