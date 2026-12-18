package app

import (
	"fmt"
	"unicode/utf8"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type operatorListFilter struct {
	Notice               string
	Scope                operatorPageSelection
	DetailTab, ConfigTab int
	Query                string
	Focused              bool
	ReturnID             string
	ReturnRow            int
}

func (m operatorModel) listFilterCurrent() bool {
	return m.listFilter != nil && m.navigationItem == "" && m.navigationItemID == "" && m.listFilter.Scope == m.pageSelection() && m.listFilter.DetailTab == m.detailTab && m.listFilter.ConfigTab == m.configTab
}
func (m operatorModel) listFilterReadAdmitted() bool {
	return m.pageSelectionCurrent() && !m.observationDisplayBlocked() && (!m.formReadFailed() || m.observationCanRenderRetained())
}
func (m operatorModel) listFilterEligible() bool {
	if m.railFocused || m.focus != 1 || m.navigationLevel() >= 3 || m.navigationItem != "" || m.navigationItemID != "" || !m.listFilterReadAdmitted() || m.loading {
		return false
	}
	switch m.journey {
	case "overview", "graph", "config", "inbox", "queue", "audit", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "catalog", "instances", "variables", "endpoints", "health_history", "history", "setup", "declared_actions", "lifecycle", "recovery":
		return true
	}
	return false
}
func (m *operatorModel) beginListFilter() tea.Cmd {
	if !m.listFilterEligible() {
		return nil
	}
	if !m.listFilterCurrent() {
		m.listFilter = &operatorListFilter{Scope: m.pageSelection(), DetailTab: m.detailTab, ConfigTab: m.configTab, ReturnRow: m.row}
		m.rememberFilterSelection()
	}
	copy := *m.listFilter
	m.listFilter = &copy
	m.listFilter.Focused = true
	m.listFilter.Notice = ""
	return nil
}
func (m *operatorModel) rememberFilterSelection() {
	if m.listFilter == nil {
		return
	}
	keys := m.observationRowIdentities()
	m.listFilter.ReturnRow = m.row
	if m.row >= 0 && m.row < len(keys) {
		m.listFilter.ReturnID = keys[m.row]
	}
}
func (m *operatorModel) clearListFilter() {
	filter := m.listFilter
	if filter == nil {
		return
	}
	keys := m.observationRowIdentities()
	row := filter.ReturnRow
	for i, key := range keys {
		if key == filter.ReturnID && key != "" {
			row = i
			break
		}
	}
	m.listFilter = nil
	m.row = max(0, min(row, len(m.rowLines())-1))
	m.scroll = 0
}
func (m operatorModel) listFilterIndices() []int {
	return m.listFilterIndicesForRows(m.rowLines())
}
func (m operatorModel) listFilterIndicesForRows(rows []string) []int {
	query := ""
	if m.listFilterCurrent() {
		query = m.listFilter.Query
	}
	if len(rows) > 0 && m.journey == "config" && m.configTab == 0 && m.config != nil && len(rows) == len(m.config.Fields)+len(m.config.Catalogs) {
		rows = nil
		for _, field := range m.config.Fields {
			rows = append(rows, field.Selector)
		}
		for _, catalog := range m.config.Catalogs {
			rows = append(rows, catalog.Selector)
		}
	}
	return fuzzyRows(rows, query)
}
func (m *operatorModel) selectFilterMatch() {
	indices := m.listFilterIndices()
	for _, index := range indices {
		if index == m.row {
			m.rememberFilterSelection()
			return
		}
	}
	if len(indices) > 0 {
		m.row = indices[0]
		m.rememberFilterSelection()
	}
	m.scroll = 0
}
func (m *operatorModel) moveFilteredRow(key string) {
	indices := m.listFilterIndices()
	if len(indices) == 0 {
		return
	}
	selected := 0
	for i, index := range indices {
		if index == m.row {
			selected = i
			break
		}
	}
	distance := max(1, m.height-12)
	switch key {
	case "up", "k":
		selected--
	case "down", "j":
		selected++
	case "home":
		selected = 0
	case "end":
		selected = len(indices) - 1
	case "pgup":
		selected -= distance
	case "pgdown":
		selected += distance
	}
	m.row = indices[max(0, min(selected, len(indices)-1))]
	m.scroll = 0
	m.rememberFilterSelection()
}
func (m *operatorModel) handleListFilterKey(key tea.KeyMsg) bool {
	if m.listFilter != nil && !m.listFilterCurrent() {
		m.listFilter = nil
	}
	if !m.listFilterCurrent() || m.helpOpen || m.palette != nil {
		return false
	}
	if m.railFocused && !m.listFilter.Focused {
		return false
	}
	copy := *m.listFilter
	m.listFilter = &copy
	filter := m.listFilter
	if filter.Focused {
		filter.Notice = ""
	}
	if key.Type == tea.KeyCtrlC {
		return false
	}
	if filter.Focused {
		switch key.Type {
		case tea.KeyEsc:
			m.clearListFilter()
		case tea.KeyEnter:
			filter.Focused = false
		case tea.KeyBackspace, tea.KeyCtrlH:
			if filter.Query != "" {
				filter.Query = removeLastGrapheme(filter.Query)
				m.selectFilterMatch()
			}
		case tea.KeyCtrlU:
			filter.Query = ""
			m.selectFilterMatch()
		case tea.KeyUp, tea.KeyDown, tea.KeyPgUp, tea.KeyPgDown:
			m.moveFilteredRow(key.String())
		default:
			if !key.Alt && (key.Type == tea.KeyRunes || key.Type == tea.KeySpace) && utf8.RuneCountInString(filter.Query) < 128 {
				if key.Type == tea.KeySpace {
					filter.Query += " "
				} else {
					filter.Query += string(key.Runes)
				}
				m.selectFilterMatch()
			}
		}
		return true
	}
	if m.navigationLevel() >= 3 {
		return false
	}
	m.selectFilterMatch()
	switch key.String() {
	case "esc":
		level := m.navigationLevel()
		m.clearListFilter()
		return level == 1
	case "/":
		filter.Focused = true
		return true
	case "up", "down", "pgup", "pgdown", "home", "end":
		m.moveFilteredRow(key.String())
		return true
	}
	if len(m.listFilterIndices()) == 0 {
		keyName := key.String()
		rowAction := keyName == "enter"
		if m.service == "" && m.journey == "inbox" && (keyName == "m" || keyName == "H") {
			rowAction = true
		}
		if m.service == "" && m.journey == "queue" && (keyName == "P" || keyName == "K" || keyName == "Y") {
			rowAction = true
		}
		if m.service == "" && m.journey == "overview" {
			switch keyName {
			case "*", "S", "X", "R", "L", "D", "C":
				rowAction = true
			}
		}
		if rowAction {
			filter.Notice = "No filtered row is selected. Clear or change the filter."
			return true
		}
	}
	return false
}
func (m operatorModel) useListFilterView() bool {
	return m.listFilterReadAdmitted() && m.listFilterCurrent() && (m.listFilter.Focused || m.navigationLevel() < 3) && (m.listFilter.Query != "" || m.listFilter.Focused)
}
func (m operatorModel) operatorListFilterView() string {
	if m.service != "" {
		width := m.serviceContentWidth()
		var lines []string
		for _, notice := range []struct{ label, value string }{{"Storage custody: ", m.custodyWarning}, {"Warning: ", m.warning}, {"Read failed: ", m.errorText}, {"Readback: ", m.terminalRefreshWarning}} {
			if notice.value != "" {
				lines = append(lines, notice.label+operatorText(notice.value))
			}
		}
		if m.operation != nil {
			op := m.operation.Operation
			lines = append(lines, "Operation "+operatorText(op.OperationID), "  "+operatorText(op.ActionID+" "+op.Status+"/"+op.Phase))
		}
		rows := m.rowLines()
		indices := m.listFilterIndicesForRows(rows)
		if m.listFilter.Notice != "" {
			lines = append(lines, "Filter: "+operatorText(m.listFilter.Notice))
		}
		label := fmt.Sprintf("/ %s  · %d/%d", operatorText(m.listFilter.Query), len(indices), len(rows))
		if m.listFilter.Focused {
			label += " · Enter accept · Esc clear"
		}
		lines = append(lines, label)
		available := max(1, m.serviceContentHeight()-len(lines))
		selected := 0
		for i, index := range indices {
			if index == m.row {
				selected = i
			}
		}
		start := operatorVisibleStart(selected, len(indices), available)
		highlight := func(text string) string {
			return operatorRender(lipgloss.NewStyle().Bold(true).Foreground(operatorAmber), text)
		}
		for _, index := range indices[start:min(len(indices), start+available)] {
			prefix := "  "
			if index == m.row {
				prefix = "> "
			}
			row := fuzzyHighlight(operatorText(rows[index]), m.listFilter.Query, highlight)
			lines = append(lines, prefix+ui.Fit(row, width-2))
		}
		if len(indices) == 0 {
			notice := "No matching rows. / edits the filter; Esc returns to the parent."
			if m.listFilter.Focused || m.navigationLevel() == 1 {
				notice = "No matching rows. Esc clears the filter."
			}
			lines = append(lines, notice)
		}
		return m.renderServiceContent(lines)
	}

	w, h := max(1, m.width), max(1, m.height)
	_, contentWidth, innerHeight := m.l1Dimensions(w, h)
	root := m.l1RootLabel()
	sub := m.l1SubviewLabel()
	title := sub
	if title == "" {
		title = root
	}
	link := m.l1LinkState()
	hints, help := m.l1FooterHints(link)
	body := append([]string{}, m.l1NoticeLines(contentWidth)...)
	body = append(body, m.l1OperationLines(contentWidth)...)
	rows := m.rowLines()
	indices := m.listFilterIndicesForRows(rows)
	if m.listFilter.Notice != "" {
		body = append(body, operatorRender(operatorPlainStyle.Foreground(operatorAmber), " Filter: "+operatorText(m.listFilter.Notice)))
	}
	label := fmt.Sprintf("/ %s  · %d/%d", operatorText(m.listFilter.Query), len(indices), len(rows))
	if m.listFilter.Focused {
		label += " · Enter accept · Esc clear"
	}
	body = append(body, operatorRender(operatorPlainStyle.Bold(true), " "+label))
	available := max(1, innerHeight-len(body))
	selected := 0
	for i, index := range indices {
		if index == m.row {
			selected = i
		}
	}
	start := operatorVisibleStart(selected, len(indices), available)
	highlight := func(text string) string {
		return operatorRender(lipgloss.NewStyle().Bold(true).Foreground(operatorAmber), text)
	}
	for _, index := range indices[start:min(len(indices), start+available)] {
		prefix := "  "
		if index == m.row {
			prefix = "> "
		}
		row := fuzzyHighlight(operatorText(rows[index]), m.listFilter.Query, highlight)
		body = append(body, prefix+ui.Fit(row, max(1, contentWidth-2)))
	}
	if len(indices) == 0 {
		notice := "No matching rows. / edits the filter; Esc returns to the parent."
		if m.listFilter.Focused || m.navigationLevel() == 1 {
			notice = "No matching rows. Esc clears the filter."
		}
		body = append(body, notice)
	}
	if len(body) > innerHeight {
		body = body[:innerHeight]
	}
	return m.renderL1Frame(root, sub, title, link, body, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
}

func (m operatorModel) filteredRowAvailable() bool {
	return !m.listFilterCurrent() || len(m.listFilterIndices()) > 0
}
