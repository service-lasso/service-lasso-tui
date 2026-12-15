package app

import "strings"

// Help describes the same scoped dispatch model as the footer.
func (m operatorModel) operatorHelpLines() []string {
	lines := []string{"Keyboard help", m.navigationBreadcrumb(), "View: " + m.journey, "Esc / ? Close help"}
	lines = append(lines, m.footerLines(max(1, m.width))...)
	switch m.navigationLevel() {
	case 1:
		lines = append(lines, "L1 selects an item before opening L2.", "Left/Right and 1–6 change only the six L1 views.")
	case 2:
		if len(m.navigationSections()) > 1 {
			lines = append(lines, "Left/Right and section letters stay inside this item.")
		} else {
			lines = append(lines, "Keys apply only to this selected item.")
		}
		lines = append(lines, "Digits never change views here. Escape restores the L1 row.")
		if m.service != "" {
			lines = append(lines, m.serviceSectionRows(max(1, m.width))...)
		} else if len(m.navigationSections()) > 1 {
			lines = append(lines, m.navigationTabs())
		}
	case 3:
		lines = append(lines, "Keys act inside the focused task.")
		if m.bindingAllowed("esc") {
			lines = append(lines, "Escape restores its section.")
		}
		if m.bindingAllowed("ctrl+v") {
			lines = append(lines, "Ctrl+V quotes the next reserved character; paste stays literal.")
		}
	}
	if m.navigationLevel() != 3 {
		if m.service != "" && m.navigationLevel() == 2 {
			if m.bindingAllowed("L") {
				lines = append(lines, "S Start · X Stop · R Restart", "L Reload service · D Remove service", "exact Core typed phrase required")
			} else {
				lines = append(lines, "Reload service / Remove service: exact Core typed phrase required")
			}
		}
		if m.journey == "fleet" && m.navigationLevel() == 1 {
			lines = append(lines, "Runtime actions descend to L2 review before typed confirmation.")
		}
		if m.bindingAllowed(" ") {
			lines = append(lines, "Pause/resume affects periodic Stack reads only.")
		}
		if m.bindingAllowed("w") {
			lines = append(lines, "Follow reads only the selected service logs.")
		}
		if m.journey == "config" {
			lines = append(lines, "Config: Enter edits · Alt+Enter stages and returns · Ctrl+S reviews all changes.", "E opens editable scalar YAML; save still requires the exact Core phrase.", "Config history provides backups, drift and guarded restore.")
		}
	}
	if m.navigationLevel() != 3 && m.listFilterEligible() {
		lines = append(lines, "/ fuzzy filters loaded rows with a match count; Enter accepts.", "Focused Esc clears and returns to the list; accepted L2 Esc returns to L1.")
	}
	if m.navigationLevel() == 1 && (m.journey == "overview" || m.journey == "graph") {
		lines = append(lines, "[/] switches Services / Graph.")
	}
	if m.journey == "graph" && m.navigationLevel() == 1 && m.pageSelectionCurrent() && !m.graph.Stale {
		lines = append(lines, "Graph Enter inspects the admitted selected service at L2.")
	}
	if m.navigationLevel() != 3 {
		lines = append(lines, "What changed")
		for _, change := range []string{operatorKeysChanged, "p Endpoints → e · I History → i · H Health → h · D Declared actions → a Actions", "Activity Alt+V/A/Q → H/K/Y · Backups r Restore → B Restore"} {
			lines = append(lines, operatorReviewWrap(change, max(1, m.width))...)
		}
	}
	lines = append(lines, "Palette destinations show their level and breadcrumb.")
	// Keep the full registry accessible, including aliases absent from the footer.
	owner := m
	owner.helpOpen = false
	for _, group := range owner.bindings().ForScope(owner.keyScope()).Grouped() {
		entries := []string{}
		for _, binding := range group.Bindings {
			if binding.Kind == Global && len(binding.Keys.Keys()) == 1 && binding.Keys.Keys()[0] == "?" {
				continue
			}
			label := binding.Help
			if label == "" {
				label = "Compatibility"
			}
			entry := strings.Join(binding.Keys.Keys(), ", ") + " · " + label
			if enabled, reason := binding.Enabled(owner); !enabled {
				entry += " [unavailable: " + reason + "]"
			}
			entries = append(entries, entry)
		}
		lines = append(lines, group.Name+":")
		for _, entry := range entries {
			lines = append(lines, operatorReviewWrap(entry, max(1, m.width))...)
		}
	}
	width := m.width
	if width < 1 {
		width = 80
	}
	for i := range lines {
		lines[i] = padLine(operatorText(lines[i]), width)
	}
	return lines
}

// Shared-shell presentation consumes the owner-generated help body unchanged.
func (m operatorModel) operatorHelpContent() []string {
	layout := m
	layout.width = m.overlayBodyWidth()
	lines := layout.operatorHelpLines()
	if len(lines) >= 2 {
		return append(append([]string{}, lines[2:3]...), lines[4:]...)
	}
	return lines
}
func (m operatorModel) helpMaxOffset() int {
	return max(0, len(m.operatorHelpContent())-m.overlayContentHeight())
}
func (m operatorModel) operatorHelpView() string {
	if m.width <= 0 || m.height <= 0 {
		return strings.Join(m.operatorHelpLines(), "\n")
	}
	lines := m.operatorHelpContent()
	height := m.overlayContentHeight()
	if len(lines) > height {
		offset := min(max(0, m.helpOffset), len(lines)-height)
		lines = lines[offset : offset+height]
	}
	return m.overlayScreen("Keyboard help", lines)
}
