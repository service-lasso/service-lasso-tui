# Dependency compatibility

The application replaces `github.com/charmbracelet/bubbletea v1.3.10` with
`./bubbletea` (the maintained terminal-input fork).

Phase 1a (#266) uses `github.com/charmbracelet/bubbles v0.21.0`, whose `key`
package is compatible with Bubble Tea v1 KeyMsg and the existing Go 1.26.11
toolchain. It does not introduce Tea v2. Local test/build and platform CI verify
the fork together with the dependency; textinput/viewport remain available to
the Phase 1 shell/component work.
