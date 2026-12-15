package app

import (
	"fmt"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

func workspaceUnavailable(value string) string {
	if value != "" {
		return operatorText(value)
	}
	return "Not reported by Core"
}
func (m operatorModel) serviceStatusRows() []string {
	s := m.detail.Summary
	rows := []string{"Process     " + operatorText(stackRunningLabel(s.Running)), "Health      " + detailObservation(s.HealthStatus), "Installed   " + detailObservation(s.Installed), "Configured  " + detailObservation(s.Configured)}
	w := m.currentWorkspace()
	if trend := workspaceCheckTrend(w.Checks); trend != "" {
		rows[1] += " · " + trend
	}
	if w.Runtime != nil {
		rows = append(rows, "Uptime      "+stackUptime(w.Runtime.UptimeMS, ""), "Restarts    "+stackRestartCount(*w.Runtime, ""))
	}
	if w.Runtime == nil && w.RuntimeError != "" {
		rows = append(rows, "Runtime · "+operatorText(w.RuntimeError))
	}
	if w.Checks == nil && w.ChecksError != "" {
		rows = append(rows, "Checks · "+operatorText(w.ChecksError))
	}
	rows = append(rows, "PID/build/isolation: not reported")
	return rows
}
func (m operatorModel) serviceEndpointRows() []string {
	detail := m.detail
	rows := []string{}
	for _, e := range detail.Endpoints {
		port := "not reported"
		if e.Port != nil {
			port = fmt.Sprint(*e.Port)
		}
		rows = append(rows, operatorText(e.Label)+" · "+operatorText(e.Protocol)+" "+port+" · "+operatorReason(e.Availability))
	}
	for _, d := range detail.Dependencies {
		rows = append(rows, operatorText(d.FromServiceID)+" → "+operatorText(d.ToServiceID)+" · "+detailObservation(d.State))
	}
	if len(rows) == 0 {
		rows = []string{"No endpoints or dependencies reported."}
	}
	return rows
}
func (m operatorModel) serviceActionRows() []string {
	w := m.currentWorkspace()
	rows := []string{}
	for _, action := range []struct{ key, id, label string }{{"S", "service_start", "Start"}, {"X", "service_stop", "Stop"}, {"R", "service_restart", "Restart"}, {"L", "service_reload", "Reload"}, {"D", "service_remove_retain_data", "Remove"}} {
		state := workspaceUnavailable(w.ActionsError)
		if w.Lifecycle != nil {
			state = "Not advertised by Core"
			if !w.Lifecycle.Availability.Available {
				state = operatorReason(w.Lifecycle.Availability)
			}
			for _, c := range w.Lifecycle.Capabilities {
				if c.ID == action.id && w.Lifecycle.Availability.Available {
					state = operatorReason(c.Availability)
					break
				}
			}
		}
		if action.id == "service_remove_retain_data" {
			state = workspaceUnavailable(w.RemovalError)
			if w.Removal != nil {
				state = operatorReason(w.Removal.Availability)
			}
		}
		rows = append(rows, action.key+" "+action.label+" · "+state)
	}
	return rows
}
func (m operatorModel) workspaceLogRows() []string {
	w := m.currentWorkspace()
	if len(w.Logs) == 0 {
		if w.LogsLoaded {
			return []string{"No logs yet in this observation."}
		}
		return []string{workspaceUnavailable(w.LogsError)}
	}
	rows := make([]string, 0, len(w.Logs))
	for _, r := range w.Logs {
		rows = append(rows, operatorText(r.Time)+" "+operatorText(r.Stream)+" "+operatorText(r.Text))
	}
	return rows
}
func overviewPanel(title string, rows []string, width, height int) []string {
	return (ui.Panel{Title: title, Lines: rows, Width: width, Height: height, Theme: operatorUITheme()}).Render()
}
func pairOverviewPanels(a, b []string) []string {
	rows := make([]string, max(len(a), len(b)))
	for i := range rows {
		if i < len(a) {
			rows[i] = a[i]
		}
		if i < len(b) {
			rows[i] += " " + b[i]
		}
	}
	return rows
}
func (m operatorModel) serviceOverviewPanels(width int) []string {
	left := (width - 1) / 2
	right := width - left - 1
	upper := max(len(m.serviceStatusRows()), len(m.serviceEndpointRows())) + 2
	lower := max(len(m.serviceActionRows()), len(m.workspaceLogRows())) + 2
	status := overviewPanel("Status", m.serviceStatusRows(), left, upper)
	endpoints := overviewPanel("Endpoints & dependencies", m.serviceEndpointRows(), right, upper)
	actions := overviewPanel("Actions", m.serviceActionRows(), left, lower)
	logs := overviewPanel("Recent logs", m.workspaceLogRows(), right, lower)
	return append(pairOverviewPanels(status, endpoints), pairOverviewPanels(actions, logs)...)
}
func (m operatorModel) serviceOverviewBody(width, height int) []string {
	rows := m.serviceOverviewPanels(width)
	start := operatorVisibleStart(m.row, len(rows), height)
	end := min(len(rows), start+max(0, height))
	out := append([]string(nil), rows[start:end]...)
	for len(out) < height {
		out = append(out, strings.Repeat(" ", width))
	}
	return out
}

func workspaceFacts(w operatorWorkspace) string {
	parts := []string{}
	if w.Runtime != nil {
		if w.Runtime.UptimeMS != nil {
			parts = append(parts, "uptime "+stackUptime(w.Runtime.UptimeMS, ""))
		}
		if w.Runtime.RestartCount != nil {
			parts = append(parts, fmt.Sprintf("restarts %d", *w.Runtime.RestartCount))
		}
	}
	return strings.Join(parts, " · ")
}

func (m operatorModel) serviceOverviewSemanticRows() []string {
	rows := []string{""}
	for _, group := range []struct {
		label string
		rows  []string
	}{{"Status", m.serviceStatusRows()}, {"Endpoints & dependencies", m.serviceEndpointRows()}, {"Actions", m.serviceActionRows()}, {"Recent logs", m.workspaceLogRows()}} {
		for _, row := range group.rows {
			rows = append(rows, group.label+" · "+row)
		}
	}
	return rows
}
