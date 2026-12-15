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
				lines = append(lines, "L Reload service · d Remove service; exact Core typed phrase required")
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
			lines = append(lines, "Config history provides backups, drift and guarded restore.")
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
func (m operatorModel) helpMaxOffset() int {
	return max(0, len(m.operatorHelpLines())-max(1, m.height))
}
func (m operatorModel) operatorHelpView() string {
	lines := m.operatorHelpLines()
	if m.height > 0 && len(lines) > m.height {
		offset := min(max(0, m.helpOffset), len(lines)-m.height)
		lines = lines[offset : offset+m.height]
	}
	return strings.Join(lines, "\n")
}
