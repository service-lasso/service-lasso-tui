package app

import (
	"context"
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss/tree"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type operatorDependencyDetail struct {
	Detail     api.OperatorDetail
	Graph      operatorGraphState
	GraphError error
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
	width := max(20, m.width-4)
	lines := []string{m.operatorConnectionHeader(width), m.navigationBreadcrumb()}
	tabs := m.rootTabRows(width)
	lines = append(lines, tabs...)
	footers := m.footerLines(width)
	rows := m.rowLines()
	height := max(2, m.height-len(lines)-len(footers))
	body := []string{"Dependency order (derived from admitted edges) · runtime state unknown unless current Overview supplies it"}
	if !m.graph.Complete {
		body = append(body, "Graph page incomplete · n loads the next admitted page")
	}
	start := operatorVisibleStart(m.row, len(rows), height-len(body))
	for i := start; i < min(len(rows), start+height-len(body)); i++ {
		prefix := "  "
		if i == m.row {
			prefix = "> "
		}
		body = append(body, prefix+rows[i])
	}
	if len(rows) == 0 {
		body = append(body, "No graph nodes reported")
	}
	lines = append(lines, body...)
	lines = append(lines, footers...)
	return m.composeReadScreen(lines, len(tabs), len(footers))
}
