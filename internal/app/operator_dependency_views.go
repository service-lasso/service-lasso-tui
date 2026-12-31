package app

import (
	"context"
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/lipgloss/tree"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type operatorDependencyDetail struct {
	Detail       api.OperatorDetail
	Graph        operatorGraphState
	GraphError   error
	Trust        *api.TrustServicesResult
	TrustPending bool
}
type operatorDependencyObservation struct {
	Scope operatorPageSelection
	Graph operatorGraphState
	Err   error
}

func readDependencyGraph(ctx context.Context, client *api.Client, binding api.OperatorContext) (operatorGraphState, error) {
	graph := operatorGraphState{}
	if err := operatorSameContext(ctx, client, binding); err != nil {
		return graph, err
	}
	var cursor *string
	for {
		page, err := client.OperatorGraph(ctx, cursor)
		if err != nil {
			return graph, err
		}
		if err = graph.append(page, cursor); err != nil {
			return graph, err
		}
		if graph.Next == nil {
			break
		}
		cursor = graph.Next
	}
	if err := operatorSameContext(ctx, client, binding); err != nil {
		return operatorGraphState{}, err
	}
	return graph, nil
}
func dependencyEdgeLabel(id, state string) string {
	glyph := "?"
	if state == "satisfied" {
		glyph = "●"
	} else if state == "blocked" {
		glyph = "!"
	}
	return glyph + " " + operatorText(id) + " [" + state + "]"
}
func (m operatorModel) dependencySectionRows() []string {
	if m.detail == nil {
		return nil
	}
	depends := tree.New().Root("Depends on")
	for _, edge := range m.detail.Dependencies {
		depends.Child(dependencyEdgeLabel(edge.FromServiceID, edge.State))
	}
	if len(m.detail.Dependencies) == 0 {
		depends.Child("No dependencies reported")
	}
	dependents := tree.New().Root("Dependents")
	observation := m.dependencyGraph
	if observation == nil || observation.Scope != m.pageSelection() {
		dependents.Child("Unknown · current graph read required")
	} else if observation.Err != nil || observation.Graph.Stale || operatorSnapshotExpired(observation.Graph.Expiry, time.Now()) {
		dependents.Child("Unavailable · refresh dependencies")
	} else {
		count := 0
		for _, edge := range observation.Graph.Edges {
			if edge.FromServiceID == m.service {
				dependents.Child(dependencyEdgeLabel(edge.ToServiceID, edge.State))
				count++
			}
		}
		if count == 0 {
			dependents.Child("No dependents reported")
		}
	}
	return append(strings.Split(depends.String(), "\n"), strings.Split(dependents.String(), "\n")...)
}
func (m operatorModel) graphTreeRows() []dependencyTreeRow {
	selection, admitted := m.pageSelections["overview"]
	states := map[string]string{}
	order := map[string]int{}
	if admitted && selection.Epoch == m.epoch && selection.Binding == m.binding && m.services.Snapshot != "" && !m.services.Stale && !operatorSnapshotExpired(m.services.Expiry, time.Now()) {
		for index, service := range m.services.Rows {
			states[service.ServiceID] = service.Running
			order[service.ServiceID] = index
		}
	}
	rows := dependencyTreeRows(m.graph.Nodes, m.graph.Edges, order)
	for i, row := range rows {
		state := "unknown"
		if states[row.ServiceID] == "yes" {
			state = "running"
		} else if states[row.ServiceID] == "no" {
			state = "stopped"
		}
		label := rows[i].Label
		trimmed := strings.TrimLeft(label, " ")
		prefix := label[:len(label)-len(trimmed)]
		if strings.HasPrefix(trimmed, "● ") || strings.HasPrefix(trimmed, "? ") {
			glyph := "?"
			if state == "running" {
				glyph = "●"
			} else if state == "stopped" {
				glyph = "○"
			}
			parts := strings.SplitN(trimmed, " ", 2)
			rows[i].Label = prefix + glyph + " " + parts[1]
		}
		rows[i].Label += " · " + state
	}
	return rows
}
func (m *operatorModel) openGraphService() tea.Cmd {
	if m.journey != "graph" || m.navigationLevel() != 1 || !m.pageSelectionCurrent() || m.loading || m.graph.Stale || operatorSnapshotExpired(m.graph.Expiry, time.Now()) {
		return nil
	}
	rows := m.graphTreeRows()
	if m.row < 0 || m.row >= len(rows) {
		return nil
	}
	id := rows[m.row].ServiceID
	present := false
	for _, node := range m.graph.Nodes {
		if node.ServiceID == id && node.Presence == "present" {
			present = true
		}
	}
	if !present {
		m.warning = "This dependency is not a present service in the admitted graph."
		return nil
	}
	m.rememberJourneyPosition()
	m.navigationEnter()
	m.stopLogFollow()
	m.invalidate()
	m.service = id
	m.journey = "detail"
	m.detailTab = 0
	m.focus = 1
	m.row = 0
	m.scroll = 0
	return m.load(nil)
}
func (m operatorModel) operatorGraphTreeView() string {
	w, h := max(1, m.width), max(1, m.height)
	_, contentWidth, innerHeight := m.l1Dimensions(w, h)
	link := m.l1LinkState()
	hints, help := m.l1FooterHints(link)
	var content []string
	if m.discovery == nil || link == stackLinkOffline && m.errorText != "" {
		lines := m.l1ConnectingLines(link, contentWidth, nil)
		lines = append(lines, m.l1ExtraCenteredLines(contentWidth)...)
		content = m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame("Stack", "Graph", "Graph", link, content, nil, false, hints, help, nil)
	}
	rows := m.rowLines()
	if m.loading || !m.pageSelectionCurrent() || m.observationDisplayBlocked() || len(rows) == 0 {
		lines := []l1CenteredLine{}
		titleStyle := operatorPlainStyle.Bold(true)
		mutedStyle := operatorPlainStyle.Foreground(operatorMuted)
		if m.loading {
			lines = append(lines, l1CenteredLine{Text: "Loading Graph…", Style: titleStyle})
		}
		if !m.pageSelectionCurrent() {
			lines = append(lines, l1CenteredLine{Text: "No read loaded for this selection.", Style: mutedStyle})
		}
		if len(rows) == 0 && m.pageSelectionCurrent() && !m.loading && m.errorText == "" {
			lines = append(lines, l1CenteredLine{Text: "No graph nodes reported.", Style: mutedStyle})
		}
		if len(lines) == 0 {
			lines = append(lines, l1CenteredLine{Text: "Loading Graph…", Style: titleStyle})
		}
		appendError := func(text string, style lipgloss.Style) {
			for _, line := range wrapPlainWords(strings.TrimSpace(operatorText(text)), max(1, contentWidth-2)) {
				lines = append(lines, l1CenteredLine{Text: line, Style: style})
			}
		}
		if m.errorText != "" {
			appendError(m.errorText, operatorPlainStyle)
		}
		if m.warning != "" {
			appendError("Notice: "+m.warning, mutedStyle)
		}
		if m.custodyWarning != "" {
			appendError("Storage custody: "+m.custodyWarning, mutedStyle)
		}
		if m.terminalRefreshWarning != "" {
			appendError("Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.", mutedStyle)
		}
		content = m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame("Stack", "Graph", "Graph", link, content, nil, false, hints, help, nil)
	}

	muted := operatorPlainStyle.Foreground(operatorMuted)
	noticeStyle := operatorPlainStyle.Foreground(operatorAmber)
	errorStyle := operatorPlainStyle.Foreground(operatorCoral)
	body := []string{}
	addWrapped := func(text string, style lipgloss.Style) {
		for _, line := range wrapPlainWords(operatorText(text), max(1, contentWidth-1)) {
			body = append(body, operatorRender(style, " "+line))
		}
	}
	if m.errorText != "" {
		addWrapped("Error: "+m.errorText, errorStyle)
	}
	if m.warning != "" {
		addWrapped(m.warningLineText(), noticeStyle)
	}
	if m.custodyWarning != "" {
		addWrapped("Storage custody: "+m.custodyWarning, noticeStyle)
	}
	if m.terminalRefreshWarning != "" {
		addWrapped("Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.", noticeStyle)
	}
	addWrapped("Dependency order (derived from admitted edges) · runtime state unknown unless current Overview supplies it", muted)
	if !m.graph.Complete {
		addWrapped("Graph page incomplete · n loads the next admitted page", muted)
	}
	available := max(0, innerHeight-len(body))
	start := operatorVisibleStart(m.row, len(rows), max(1, available))
	for i := start; i < len(rows) && len(body) < innerHeight; i++ {
		prefix := "  "
		style := operatorPlainStyle
		if i == m.row && m.focus == 1 && !m.railFocused {
			prefix = "> "
			style = operatorPlainStyle.Foreground(operatorTeal).Bold(true)
		}
		body = append(body, stackPlainLine(style, prefix+rows[i], contentWidth))
	}
	for len(body) < innerHeight {
		body = append(body, operatorRender(operatorPlainStyle, strings.Repeat(" ", contentWidth)))
	}
	content = body
	return m.renderL1Frame("Stack", "Graph", "Graph", link, content, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
}
