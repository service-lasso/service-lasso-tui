package app

import "strings"

// Help describes the same scoped dispatch model as the footer.
func (m operatorModel) operatorHelpView() string {
	lines := []string{"Keyboard help", m.navigationBreadcrumb(), "View: " + m.journey, m.navigationFooter(), operatorGlobalFooter, "Esc / ? Close help"}
	switch m.navigationLevel() {
	case 1:
		lines = append(lines, "Enter opens the selected item at L2.", "Left/Right and 1–6 change only the six L1 views.")
	case 2:
		lines = append(lines, "Left/Right and section letters stay inside this item.", "Digits never change views here. Escape restores the L1 row.", m.navigationTabs())
	case 3:
		lines = append(lines, "Keys act inside the focused task. Escape restores its section.", "Ctrl+V quotes the next reserved character; paste stays literal.")
	}
	if m.navigationLevel() != 3 {
		if m.journey == "instances" && m.navigationLevel() == 1 {
			lines = append(lines, "Alt+C Cycle configured profiles in this session")
		}
		if m.service != "" && m.navigationLevel() == 2 {
			lines = append(lines, "L Reload service · d Remove service; exact Core typed phrase required")
		}
		if m.journey == "fleet" && m.navigationLevel() == 1 {
			lines = append(lines, "A Start all · Z Stop all: L2 review, Enter typed confirmation")
		}
		if m.journey == "overview" {
			lines = append(lines, "Space Pause/resume stack refresh · F Favorites filter")
		}
		if m.journey == "config" {
			lines = append(lines, "h Open Config history with backups, drift and guarded restore")
		}
		if len(operatorFilterValues(m.journey)) > 1 {
			lines = append(lines, "f Cycle filter")
		}
		if operatorPagedJourney(m.journey) {
			lines = append(lines, "n Next page when available")
		}
	}
	lines = append(lines, "Palette destinations show their level and breadcrumb.")
	width := m.width
	if width < 1 {
		width = 80
	}
	for i := range lines {
		lines[i] = padLine(operatorText(lines[i]), width)
	}
	if m.height > 0 && len(lines) > m.height {
		lines = lines[:m.height]
	}
	return strings.Join(lines, "\n")
}
