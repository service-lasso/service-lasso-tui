package app

import (
	"fmt"
	"reflect"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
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

type l2RailEntryKind uint8

const (
	l2RailL1Root l2RailEntryKind = iota
	l2RailL1Sub
	l2RailServiceHeader
	l2RailServiceSection
)

type l2RailEntry struct {
	Kind         l2RailEntryKind
	RootIndex    int
	HasChildren  bool
	Expanded     bool
	Label        string
	Journey      string
	Active       bool
	Section      operatorSection
	SectionIndex int
}

func l2RailServiceLabel(id string) string {
	id = operatorText(id)
	const maxIDWidth = 12
	if ansi.StringWidth(id) > maxIDWidth {
		id = ansi.Truncate(id, maxIDWidth, "…")
	}
	return "  " + id + " ▾"
}

func (m operatorModel) l2RailEntries() []l2RailEntry {
	entries := make([]l2RailEntry, 0, len(operatorServiceSections)+12)
	entries = append(entries, l2RailEntry{
		Kind:        l2RailL1Root,
		RootIndex:   0,
		HasChildren: true,
		Expanded:    true,
		Label:       "1 Stack ▾",
		Journey:     operatorRoots[0],
	})
	for _, sub := range m.l1SubviewsForRoot(0) {
		label := "    " + sub.Label
		if sub.Journey == "overview" {
			label = "  › Services"
		}
		entries = append(entries, l2RailEntry{
			Kind:      l2RailL1Sub,
			RootIndex: 0,
			Label:     label,
			Journey:   sub.Journey,
		})
	}
	entries = append(entries, l2RailEntry{
		Kind:  l2RailServiceHeader,
		Label: l2RailServiceLabel(m.service),
	})
	for index, section := range operatorServiceSections {
		label := section.Label
		if section.Key == "d" && label == "Dependencies" {
			label = "Deps"
		}
		entries = append(entries, l2RailEntry{
			Kind:         l2RailServiceSection,
			Label:        "    " + section.Key + " " + label,
			Active:       m.navigationSectionCurrent(section),
			Section:      section,
			SectionIndex: index,
		})
	}
	for root := 1; root < len(operatorRoots); root++ {
		hasChildren := l1RootHasChildren(root)
		expanded := hasChildren && m.l1RootExpanded(root)
		label := fmt.Sprintf("%d %s", root+1, operatorRootLabels[root])
		if hasChildren {
			label += " " + l1RailChevron(expanded)
		}
		entries = append(entries, l2RailEntry{
			Kind:        l2RailL1Root,
			RootIndex:   root,
			HasChildren: hasChildren,
			Expanded:    expanded,
			Label:       label,
			Journey:     operatorRoots[root],
		})
		if !expanded {
			continue
		}
		for _, sub := range m.l1SubviewsForRoot(root) {
			active := m.journey == sub.Journey
			label := "    " + sub.Label
			if active {
				label = "  › " + sub.Label
			}
			entries = append(entries, l2RailEntry{
				Kind:      l2RailL1Sub,
				RootIndex: root,
				Label:     label,
				Journey:   sub.Journey,
				Active:    active,
			})
		}
	}
	return entries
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
		entries := m.l2RailEntries()
		if len(entries) == 0 {
			m.l2RailCursor = 0
			return
		}
		index := -1
		for i, entry := range entries {
			if entry.Kind == l2RailServiceSection && entry.Active {
				index = i
				break
			}
		}
		if index < 0 {
			for i, entry := range entries {
				if entry.Kind == l2RailServiceSection {
					index = i
					break
				}
			}
		}
		if index < 0 {
			index = 0
		}
		m.l2RailCursor = max(0, min(index, len(entries)-1))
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

func (m *operatorModel) focusMainFromRail() {
	m.railFocused = false
	m.focus = 1
	if m.journey == "overview" && m.navigationLevel() == 1 {
		m.stackPane = 0
		m.stackLogsDock = false
	}
}

func (m *operatorModel) navigationGoFromRail(journey string, root bool, focusMain bool) tea.Cmd {
	wasRail := m.railFocused
	cmd := m.navigationGo(journey, root)
	if focusMain {
		m.focusMainFromRail()
		return cmd
	}
	if wasRail {
		m.railFocused = true
		m.syncRailCursor()
	}
	return cmd
}

func (m operatorModel) viewsRailFocusEligible() bool {
	if !m.railFocused || m.helpOpen || m.palette != nil || m.discardQuitReview || m.settingsOpen {
		return false
	}
	level := m.navigationLevel()
	return level == 1 || level == 2 && m.service != ""
}

func unknownCSISequenceBytes(message tea.Msg) ([]byte, bool) {
	value := reflect.ValueOf(message)
	if !value.IsValid() || value.Kind() != reflect.Slice || value.Type().Elem().Kind() != reflect.Uint8 {
		return nil, false
	}
	data := make([]byte, value.Len())
	for i := range data {
		data[i] = byte(value.Index(i).Uint())
	}
	if len(data) < 3 || data[0] != 0x1b || data[1] != '[' {
		return nil, false
	}
	return data, true
}

func ctrlEnterMessage(message tea.Msg) bool {
	if msg, ok := message.(tea.KeyMsg); ok {
		return !msg.Paste && msg.String() == "ctrl+enter"
	}
	if stringer, ok := message.(fmt.Stringer); ok && stringer.String() == "ctrl+enter" {
		return true
	}
	data, ok := unknownCSISequenceBytes(message)
	if !ok {
		return false
	}
	switch string(data[2:]) {
	case "13;5u", "27;5;13~", "13;5~":
		return true
	}
	return false
}

func (m *operatorModel) openRailSelectionFocusMain() tea.Cmd {
	if !m.viewsRailFocusEligible() {
		return nil
	}
	switch m.navigationLevel() {
	case 1:
		return m.l1RailActivate(false, true)
	case 2:
		if m.service != "" {
			return m.l2RailOpen("enter", true)
		}
	}
	return nil
}

func (m *operatorModel) l1RailActivate(expand bool, focusMain bool) tea.Cmd {
	entry, ok := m.l1RailCurrentEntry()
	if !ok {
		return nil
	}
	if expand && !entry.IsSub && entry.HasChildren && !entry.Expanded {
		if m.l1RailExpanded == nil {
			m.l1RailExpanded = map[int]bool{}
		}
		m.l1RailExpanded[entry.RootIndex] = true
		return nil
	}
	if m.navigationLevel() == 1 && m.service == "" && m.journey == entry.Journey {
		if focusMain {
			m.focusMainFromRail()
		} else {
			m.railFocused = true
		}
		return nil
	}
	return m.navigationGoFromRail(entry.Journey, true, focusMain)
}

func (m *operatorModel) l1RailRight() tea.Cmd {
	return m.l1RailActivate(true, false)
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
	return m.l1RailActivate(false, false)
}

func (m *operatorModel) moveL2RailCursor(key string) {
	entries := m.l2RailEntries()
	if len(entries) == 0 {
		m.l2RailCursor = 0
		return
	}
	cursor := max(0, min(m.l2RailCursor, len(entries)-1))
	switch key {
	case "up":
		cursor--
	case "down", "j":
		cursor++
	case "home":
		cursor = 0
	case "end":
		cursor = len(entries) - 1
	}
	m.l2RailCursor = max(0, min(cursor, len(entries)-1))
}

func (m *operatorModel) l2RailOpen(key string, focusMain bool) tea.Cmd {
	entries := m.l2RailEntries()
	if len(entries) == 0 {
		return nil
	}
	index := max(0, min(m.l2RailCursor, len(entries)-1))
	m.l2RailCursor = index
	entry := entries[index]
	switch entry.Kind {
	case l2RailServiceSection:
		if entry.Active {
			if focusMain {
				m.focusMainFromRail()
			} else {
				m.railFocused = true
			}
			return nil
		}
		m.navigationSectionMode(entry.Section)
		return m.navigationGoFromRail(entry.Section.Journey, false, focusMain)
	case l2RailServiceHeader:
		if focusMain {
			m.focusMainFromRail()
		} else {
			m.railFocused = true
		}
		return nil
	case l2RailL1Root:
		if entry.HasChildren && !entry.Expanded && key == "right" {
			if m.l1RailExpanded == nil {
				m.l1RailExpanded = map[int]bool{}
			}
			m.l1RailExpanded[entry.RootIndex] = true
			return nil
		}
		return m.navigationGoFromRail(entry.Journey, true, focusMain)
	case l2RailL1Sub:
		return m.navigationGoFromRail(entry.Journey, true, focusMain)
	}
	return nil
}

func (m *operatorModel) l2RailLeft() tea.Cmd {
	entries := m.l2RailEntries()
	if len(entries) == 0 {
		return nil
	}
	index := max(0, min(m.l2RailCursor, len(entries)-1))
	m.l2RailCursor = index
	entry := entries[index]
	switch entry.Kind {
	case l2RailServiceSection:
		for i, candidate := range entries {
			if candidate.Kind == l2RailServiceHeader {
				m.l2RailCursor = i
				break
			}
		}
	case l2RailServiceHeader:
		for i, candidate := range entries {
			if candidate.Kind == l2RailL1Root && candidate.RootIndex == 0 {
				m.l2RailCursor = i
				break
			}
		}
	case l2RailL1Sub:
		for i, candidate := range entries {
			if candidate.Kind == l2RailL1Root && candidate.RootIndex == entry.RootIndex {
				m.l2RailCursor = i
				break
			}
		}
	case l2RailL1Root:
		if entry.RootIndex == 0 {
			return nil
		}
		if entry.HasChildren && entry.Expanded {
			if m.l1RailExpanded == nil {
				m.l1RailExpanded = map[int]bool{}
			}
			m.l1RailExpanded[entry.RootIndex] = false
			updated := m.l2RailEntries()
			if len(updated) > 0 {
				m.l2RailCursor = max(0, min(m.l2RailCursor, len(updated)-1))
			}
		}
	}
	return nil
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
