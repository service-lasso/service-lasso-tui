package app

import "strings"

// Help is read-only UI state: it never loads a journey or creates a draft.
func (m operatorModel) operatorHelpView() string {
	focus := "Rows"
	if m.focus == 0 {
		focus = "Views"
	}
	lines := []string{"Keyboard help", "View: " + m.journey + " · Focus: " + focus,
		"Esc / ?  Close help", "Ctrl+K / :  Open command palette after closing help", "Tab / Shift+Tab  Switch focus", "←/→  Change view",
		"↑/↓ / j/k  Select row", "PgUp/PgDn / Home/End  Move selection",
		"r  Refresh authoritative state", "q  Quit after closing help · Ctrl+C  Quit now"}
	if m.focus == 0 {
		lines = append(lines, "Enter  Open selected view")
	} else {
		switch m.journey {
		case "overview":
			lines = append(lines, "Enter  Inspect selected service", "a  Open lifecycle actions", "L  Reload service · d  Remove service", "A/Z  Start all / Stop all · R  Recovery", "F  Favorites filter")
			if m.operation == nil {
				lines = append(lines, "Space  Pause/resume stack refresh")
			}
		case "detail":
			lines = append(lines, "1/2/3  Detail tabs", "a  Lifecycle actions · L  Reload service · d  Remove service", "l  Logs · t  Terminal · R  Recovery")
			if m.pinnedReleaseRow() {
				lines = append(lines, "Enter/e  Open pinned release")
			}
		case "logs":
			lines = append(lines, "/  Search logs", "w  Follow logs")
		case "catalog":
			lines = append(lines, "Enter  Read availability and preview an install")
		case "register":
			lines = append(lines, "Enter  Open the released-service registration form")
		case "instances":
			lines = append(lines, "Enter  Switch session to a selected loopback instance")
		case "config":
			if m.configTab == 1 {
				lines = append(lines, "Enter  Open the selected backup diff",
					"r  Restore the selected backup, or refresh when no backup row is selected",
					"n  Next backup page · Esc close an open diff · h return to the Config form")
			} else {
				lines = append(lines, "Enter/e  Inspect or edit available selected row",
					"h  Open Config history with backups, drift and guarded restore")
			}
		case "fleet":
			lines = append(lines, "A/Z  Start all / Stop all", "↑/↓  Select a fleet action", "Enter/e  Inspect or edit available selected row")
			if m.fleet != nil && m.fleet.Extended {
				lines = append(lines, "Reload and automatic startup use the same typed confirmation and readback")
			}
		case "lifecycle", "setup", "declared_actions", "updates", "removal", "metadata", "inbox", "queue", "recovery":
			lines = append(lines, "Enter/e  Inspect or edit available selected row")
		}
		if len(operatorFilterValues(m.journey)) > 1 {
			lines = append(lines, "f  Cycle filter")
		}
		if operatorPagedJourney(m.journey) {
			lines = append(lines, "n  Next page when available")
		}
		if operatorJourneyNeedsService(m.journey) || m.journey == "fleet" {
			lines = append(lines, "g  Return to stack")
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
