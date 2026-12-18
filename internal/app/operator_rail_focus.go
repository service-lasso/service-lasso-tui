package app

import (
	"fmt"

	tea "github.com/charmbracelet/bubbletea"
)

type l1RailEntry struct {
	RootIndex   int
	IsSub       bool
	HasChildren bool
	Expanded    bool
	Label       string
	Journey     string
	Active      bool
}

func l1RootHasChildren(root int) bool {
	return root == 0 || root == 2 || root == 4
}

func (m operatorModel) l1RootExpanded(root int) bool {
	if m.l1RailExpanded != nil {
		if expanded, ok := m.l1RailExpanded[root]; ok {
			return expanded
		}
	}
	return root == operatorRoot(m.journey) && l1RootHasChildren(root)
}

func (m operatorModel) l1SubviewsForRoot(root int) []l1SubView {
	switch root {
	case 0:
		return []l1SubView{{"Services", "overview"}, {"Graph", "graph"}}
	case 2:
		return []l1SubView{{"Inbox", "inbox"}, {"Queue", "queue"}, {"Audit", "audit"}}
	case 4:
		return []l1SubView{
			{"Security", "security"},
			{"MCP", "mcp"},
			{"Network", "network"},
			{"Installed", "installed"},
			{"Routes", "routes"},
			{"Telemetry", "telemetry"},
			{"Secrets", "secrets_broker"},
			{"Register", "register"},
		}
	}
	return nil
}

func (m operatorModel) l1RailEntries() []l1RailEntry {
	activeRoot := operatorRoot(m.journey)
	entries := make([]l1RailEntry, 0, len(operatorRoots)+10)
	for root := range operatorRoots {
		hasChildren := l1RootHasChildren(root)
		expanded := hasChildren && m.l1RootExpanded(root)
		entries = append(entries, l1RailEntry{
			RootIndex:   root,
			HasChildren: hasChildren,
			Expanded:    expanded,
			Label:       fmt.Sprintf("%d %s", root+1, operatorRootLabels[root]),
			Journey:     operatorRoots[root],
			Active:      root == activeRoot,
		})
		if !expanded {
			continue
		}
		for _, sub := range m.l1SubviewsForRoot(root) {
			entries = append(entries, l1RailEntry{
				RootIndex: root,
				IsSub:     true,
				Label:     sub.Label,
				Journey:   sub.Journey,
				Active:    m.journey == sub.Journey,
			})
		}
	}
	return entries
}

func (m *operatorModel) syncRailCursor() {
	if m.navigationLevel() == 1 {
		entries := m.l1RailEntries()
		if len(entries) == 0 {
			m.l1RailCursor = 0
			return
		}
		index := -1
		for i, entry := range entries {
			if entry.IsSub && entry.Active {
				index = i
				break
			}
		}
		if index < 0 {
			for i, entry := range entries {
				if entry.Active {
					index = i
					break
				}
			}
		}
		if index < 0 {
			for i, entry := range entries {
				if entry.Journey == m.journey {
					index = i
					break
				}
			}
		}
		if index < 0 {
			index = 0
		}
		m.l1RailCursor = max(0, min(index, len(entries)-1))
		return
	}
	if m.navigationLevel() == 2 && m.service != "" {
		index := 0
		for i, section := range operatorServiceSections {
			if m.navigationSectionCurrent(section) {
				index = i
				break
			}
		}
		m.l2RailCursor = max(0, min(index, len(operatorServiceSections)-1))
	}
}

func (m *operatorModel) cyclePanelFocus(dir int) tea.Cmd {
	if m.navigationLevel() == 1 {
		if m.stackWorkspaceAvailable() {
			order := []string{"rail", "services", "inspector", "logs"}
			current := "rail"
			if !m.railFocused {
				switch m.stackPane {
				case 0:
					current = "services"
				case 1:
					current = "inspector"
				case 2:
					current = "logs"
				default:
					current = "services"
				}
			}
			position := 0
			for i, state := range order {
				if state == current {
					position = i
					break
				}
			}
			next := order[(position+dir+len(order))%len(order)]
			switch next {
			case "rail":
				if !m.railFocused {
					m.railFocused = true
					m.syncRailCursor()
				}
			case "services":
				m.railFocused = false
				m.stackPane = 0
				m.stackLogsDock = false
			case "inspector":
				m.railFocused = false
				m.stackPane = 1
				m.stackLogsDock = false
			case "logs":
				m.railFocused = false
				m.stackPane = 2
				m.stackLogsDock = true
				ticket, service := m.ticket(), m.workspaceService()
				return func() tea.Msg { return operatorWorkspaceTick{Ticket: ticket, Service: service} }
			}
			return nil
		}
		was := m.railFocused
		m.railFocused = !m.railFocused
		if m.railFocused && !was {
			m.syncRailCursor()
		}
		return nil
	}
	if m.navigationLevel() == 2 && m.service != "" {
		was := m.railFocused
		m.railFocused = !m.railFocused
		if m.railFocused && !was {
			m.syncRailCursor()
		}
	}
	return nil
}

func (m *operatorModel) moveL1RailCursor(key string) {
	entries := m.l1RailEntries()
	if len(entries) == 0 {
		m.l1RailCursor = 0
		return
	}
	cursor := max(0, min(m.l1RailCursor, len(entries)-1))
	switch key {
	case "up", "k":
		cursor--
	case "down", "j":
		cursor++
	case "home":
		cursor = 0
	case "end":
		cursor = len(entries) - 1
	}
	m.l1RailCursor = max(0, min(cursor, len(entries)-1))
}

func (m *operatorModel) l1RailCurrentEntry() (l1RailEntry, bool) {
	entries := m.l1RailEntries()
	if len(entries) == 0 {
		return l1RailEntry{}, false
	}
	m.l1RailCursor = max(0, min(m.l1RailCursor, len(entries)-1))
	return entries[m.l1RailCursor], true
}

func (m *operatorModel) l1RailRight() tea.Cmd {
	entry, ok := m.l1RailCurrentEntry()
	if !ok {
		return nil
	}
	if !entry.IsSub && entry.HasChildren && !entry.Expanded {
		if m.l1RailExpanded == nil {
			m.l1RailExpanded = map[int]bool{}
		}
		m.l1RailExpanded[entry.RootIndex] = true
		return nil
	}
	m.railFocused = false
	return m.navigationGo(entry.Journey, true)
}

func (m *operatorModel) l1RailLeft() tea.Cmd {
	entry, ok := m.l1RailCurrentEntry()
	if !ok {
		return nil
	}
	if entry.IsSub {
		entries := m.l1RailEntries()
		for i, candidate := range entries {
			if !candidate.IsSub && candidate.RootIndex == entry.RootIndex {
				m.l1RailCursor = i
				break
			}
		}
		return nil
	}
	if entry.HasChildren && entry.Expanded {
		if m.l1RailExpanded == nil {
			m.l1RailExpanded = map[int]bool{}
		}
		m.l1RailExpanded[entry.RootIndex] = false
		entries := m.l1RailEntries()
		if len(entries) > 0 {
			m.l1RailCursor = max(0, min(m.l1RailCursor, len(entries)-1))
		}
	}
	return nil
}

func (m *operatorModel) l1RailOpen() tea.Cmd {
	entry, ok := m.l1RailCurrentEntry()
	if !ok {
		return nil
	}
	m.railFocused = false
	return m.navigationGo(entry.Journey, true)
}

func (m *operatorModel) moveL2RailCursor(key string) {
	if len(operatorServiceSections) == 0 {
		m.l2RailCursor = 0
		return
	}
	cursor := max(0, min(m.l2RailCursor, len(operatorServiceSections)-1))
	switch key {
	case "up":
		cursor--
	case "down", "j":
		cursor++
	case "home":
		cursor = 0
	case "end":
		cursor = len(operatorServiceSections) - 1
	}
	m.l2RailCursor = max(0, min(cursor, len(operatorServiceSections)-1))
}

func (m *operatorModel) l2RailOpen() tea.Cmd {
	if len(operatorServiceSections) == 0 {
		return nil
	}
	index := max(0, min(m.l2RailCursor, len(operatorServiceSections)-1))
	section := operatorServiceSections[index]
	m.navigationSectionMode(section)
	m.railFocused = false
	return m.navigationGo(section.Journey, false)
}

func l1RailChevron(expanded bool) string {
	if expanded {
		return "▾"
	}
	return "▸"
}

func (m operatorModel) l1RailItemLabel(entry l1RailEntry) string {
	if entry.IsSub {
		if entry.Active {
			return "   › " + entry.Label
		}
		return "     " + entry.Label
	}
	label := " " + entry.Label
	if entry.HasChildren {
		label += " " + l1RailChevron(entry.Expanded)
	}
	return label
}
