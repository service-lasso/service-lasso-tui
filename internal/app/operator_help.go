package app

import "strings"

// Help is read-only UI state: it never loads a journey or creates a draft.
func (m operatorModel) operatorHelpView() string {
	focus := "Rows"
	if m.focus == 0 {
		focus = "Views"
	}
	lines := []string{"Keyboard help", "View: " + m.journey + " · Focus: " + focus,
		"Esc / ?  Close help", "Tab / Shift+Tab  Switch focus", "←/→  Change view",
		"↑/↓ / j/k  Select row", "PgUp/PgDn / Home/End  Move selection",
		"r  Refresh authoritative state", "q  Quit after closing help · Ctrl+C  Quit now"}
	if m.focus == 0 {
		lines = append(lines, "Enter  Open selected view")
	} else {
		switch m.journey {
		case "overview":
			lines = append(lines, "Enter  Inspect selected service", "a  Open lifecycle actions", "f  Cycle filter · F  Favorites", "Space  Pause/resume stack refresh")
		case "detail":
			lines = append(lines, "1/2/3  Detail tabs", "a  Lifecycle actions · l  Logs", "Enter/e  Inspect or edit selected row")
		case "logs":
			lines = append(lines, "f  Cycle stream · /  Search", "n  Next page · g  Return to stack")
		default:
			lines = append(lines, "Enter/e  Inspect or edit selected row", "f  Cycle available filter · n  Next page")
			if operatorJourneyNeedsService(m.journey) {
				lines = append(lines, "g  Return to stack")
			}
		}
	}
	if m.operation != nil {
		lines = append(lines, "c  Cancel only when Core advertises cancellation", "x  Clear only a settled operation")
	}
	lines = append(lines, "Help keys do not execute actions. Esc returns to the current view.")
	width := m.width
	if width < 1 {
		width = 80
	}
	for i := range lines {
		lines[i] = padLine(lines[i], width)
	}
	if m.height > 0 && len(lines) > m.height {
		lines = lines[:m.height]
	}
	return strings.Join(lines, "\n")
}
