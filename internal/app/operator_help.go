package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"strings"
)

// Help describes the same scoped dispatch model as the footer.
func (m operatorModel) operatorHelpLines() []string {
	return m.operatorHelpLinesWrapped(m.width)
}

func (m operatorModel) operatorHelpLinesWrapped(width int) []string {
	if width < 1 {
		width = m.width
	}
	if width < 1 {
		width = 80
	}
	lines := []string{"Keyboard help", m.navigationBreadcrumb(), "View: " + m.journey, "Esc / ? Close help"}
	lines = append(lines, m.footerLines(width)...)
	switch m.navigationLevel() {
	case 1:
		lines = append(lines,
			"L1 selects an item before opening L2.",
			"Tab / Shift+Tab moves focus between the Views tree and Main panel.",
			"Views tree: ↑/↓ or j/k select · → expand/open · ← collapse · Enter/→ open and stay in Views · Ctrl+Enter opens and focuses Main · [/] subviews · Esc returns to Main panel.",
			"Main panel: ↑/↓ select · Enter activates · 1–6 jump views · ←/→ and [/] belong to the Views tree (Tab).",
		)
		if m.stackWorkspaceAvailable() {
			lines = append(lines, "Stack Tab cycles Views tree, Services, Inspector, and Logs when the dock is open.")
		}
	case 2:
		if m.service != "" {
			lines = append(lines,
				"Tab / Shift+Tab moves focus between the Views tree and Main panel.",
				"Views tree: ↑/↓ select · → expand/open · ← collapse · Enter/→ open and stay in Views · Ctrl+Enter opens and focuses Main · Esc back to L1.",
				"Main panel: ↑/↓ select · Enter task · section letters switch sections · ←/→ belong to the Views tree (Tab).",
			)
		} else if len(m.navigationSections()) > 1 {
			lines = append(lines, "Section letters stay inside this item · ←/→ belong to the Views tree (Tab).")
		} else {
			lines = append(lines, "Keys apply only to this selected item.")
		}
		lines = append(lines, "Digits never change views here. Escape restores the L1 row.")
		if m.service != "" {
			lines = append(lines, m.serviceSectionRows(width)...)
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
		if m.bindingAllowed("A") {
			lines = append(lines, "A opens publisher approval confirmation for the selected awaiting-approval service.", "Confirmation posts to Core; failed or unconfirmed responses leave approval unchanged.")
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
	if m.navigationLevel() == 1 && m.railFocused && (m.journey == "overview" || m.journey == "graph") {
		lines = append(lines, "[/] switches Services / Graph.")
	}
	if m.journey == "graph" && m.navigationLevel() == 1 && m.pageSelectionCurrent() && !m.graph.Stale {
		lines = append(lines, "Graph Enter inspects the admitted selected service at L2.")
	}
	if m.navigationLevel() != 3 {
		lines = append(lines, "What changed")
		for _, change := range []string{operatorKeysChanged, "p Endpoints → e · I History → i · H Health → h · D Declared actions → a Actions", "Activity Alt+V/A/Q → H/K/Y · Backups r Restore → B Restore"} {
			lines = append(lines, operatorReviewWrap(change, width)...)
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
			lines = append(lines, operatorReviewWrap(entry, width)...)
		}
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
	width := max(1, layout.width)
	lines := m.operatorHelpLinesWrapped(width)
	if len(lines) >= 4 {
		lines = append(append([]string{}, lines[1], lines[2]), lines[4:]...)
	}
	if m.helpQuery != "" {
		filtered := []string{}
		for _, line := range lines {
			if strings.Contains(strings.ToLower(line), strings.ToLower(m.helpQuery)) {
				filtered = append(filtered, line)
			}
		}
		if len(filtered) == 0 {
			filtered = []string{"No matching Help topics or bindings."}
		}
		lines = filtered
	}
	topics := []string{}
	for _, topic := range operatorHelpTopics() {
		if m.helpQuery == "" || strings.Contains(strings.ToLower(topic), strings.ToLower(m.helpQuery)) {
			topics = append(topics, operatorReviewWrap(topic, max(1, width))...)
		}
	}
	if len(topics) > 0 {
		lines = append(lines, "How do I…")
		lines = append(lines, topics...)
	}
	if m.helpQuery != "" && len(topics) > 0 && len(lines) > 0 && lines[0] == "No matching Help topics or bindings." {
		lines = lines[1:]
	}
	status := "/ Search Help"
	if m.helpSearching {
		status = "Search: " + m.helpQuery + " · Enter accepts · Esc clears"
	} else if m.helpQuery != "" {
		status = "Search: " + m.helpQuery + " · / edit"
	}
	return append([]string{status}, lines...)
}
func operatorHelpTopics() []string {
	return []string{
		"Focus panels: Tab / Shift+Tab moves between the Views tree and the Main panel; Ctrl+Enter opens the selection and focuses Main; Esc from the tree returns focus.",
		"Browse L1 tree: focus the Views tree, use ↑/↓ or j/k, → expands/opens, ← collapses, Enter/→ opens and stays in Views.",
		"Open a service section: focus the Views tree at L2, use ↑/↓, Enter/→ opens and stays in Views; Ctrl+Enter opens and focuses Main.",
		"Start a stack: Fleet > Start all; review Core preview and type its exact phrase.",
		"Read logs: open a service > Logs > Enter; f follows, / searches inside the viewer.",
		"Change config: open a service > Config; Enter edits, Ctrl+S reviews staged changes.",
		"Restore a backup: service > Backups; select revision and B Restore; review and confirm.",
		"Install from catalog: Catalog > select item > Enter; review and type Core phrase.",
		"Register a release: Admin > Register; fill metadata, review and confirm.",
		"Switch instance: Instances > select configured instance > Enter; Alt+C selects a profile."}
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

func (m operatorModel) searchHelpKey(msg tea.KeyMsg) (tea.Model, tea.Cmd) {
	switch msg.Type {
	case tea.KeyCtrlC:
		return m, tea.Quit
	case tea.KeyEscape:
		m.helpSearching = false
		m.helpQuery = ""
	case tea.KeyEnter:
		m.helpSearching = false
	case tea.KeyBackspace, tea.KeyCtrlH:
		r := []rune(m.helpQuery)
		if len(r) > 0 {
			m.helpQuery = string(r[:len(r)-1])
		}
	case tea.KeyCtrlU:
		m.helpQuery = ""
	case tea.KeyRunes:
		if !msg.Alt && len([]rune(m.helpQuery))+len(msg.Runes) <= 120 {
			m.helpQuery += operatorText(string(msg.Runes))
		}
	case tea.KeySpace:
		if len(m.helpQuery) < 120 {
			m.helpQuery += " "
		}
	}
	m.helpOffset = 0
	return m, nil
}
