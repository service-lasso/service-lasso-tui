package app

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/x/ansi"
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
	rows := []string{"Process     " + operatorText(stackRunningLabel(s.Running)), "Health      " + detailObservation(s.HealthStatus), "Installed   " + detailObservation(s.Installed), "Configured  " + detailObservation(s.Configured), "Updates     " + detailObservation(s.UpdateStatus)}
	w := m.currentWorkspace()
	if w.Runtime != nil {
		rows = append(rows, "Uptime      "+stackUptime(w.Runtime.UptimeMS, ""), "Restarts    "+stackRestartCount(*w.Runtime, ""))
	}
	if w.Runtime == nil && w.RuntimeError != "" {
		rows = append(rows, "Runtime · "+operatorText(w.RuntimeError))
	}
	if w.Checks == nil && w.ChecksError != "" {
		rows = append(rows, "Checks · "+operatorText(w.ChecksError))
	}
	rows = append(rows, "PID/start/run ID: not reported by Core", "Build/isolation/install paths: not reported by Core")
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
	rows = append(rows, "Provider "+detailObservation(detail.Provider.Role)+" · "+operatorReason(detail.Provider.Availability))
	return rows
}
func (m operatorModel) serviceActionRows() []string {
	rows := []string{}
	for _, action := range []struct{ key, id, label string }{{"S", "service_start", "Start"}, {"X", "service_stop", "Stop"}, {"R", "service_restart", "Restart"}, {"L", "service_reload", "Reload"}, {"D", "service_remove_retain_data", "Remove"}} {
		rows = append(rows, action.key+" "+action.label+" · "+m.workspaceActionState(action.id))
	}
	return rows
}

func (m operatorModel) workspaceLogRows() []string {
	w := m.currentWorkspace()
	if len(w.Logs) == 0 {
		if w.InFlight {
			return []string{"Loading recent logs…"}
		}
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

type overviewGroup struct {
	title string
	rows  []string
}

// The same layout extent drives presentation and keyboard scrolling.
func (m operatorModel) overviewGroups(width int) [][]overviewGroup {
	groups := []overviewGroup{{"Status", m.serviceStatusRows()}, {"Endpoints & dependencies", m.serviceEndpointRows()}, {"Actions", m.serviceActionRows()}, {"Recent logs", m.workspaceLogRows()}}
	if width >= 96 {
		return [][]overviewGroup{groups[:3], groups[3:]}
	}
	return [][]overviewGroup{{groups[0]}, {groups[1]}, {groups[2]}, {groups[3]}}
}
func (m operatorModel) overviewRows(width int, styled bool) []string {
	out := []string{}
	for _, groups := range m.overviewGroups(width) {
		count := len(groups)
		base := (width - count + 1) / count
		widths := make([]int, count)
		wrapped := make([][]string, count)
		height := 2
		for i, g := range groups {
			widths[i] = base
			if i == count-1 {
				widths[i] = width - (base+1)*(count-1)
			}
			for _, row := range g.rows {
				wrapped[i] = append(wrapped[i], strings.Split(ansi.Wrap(row, max(1, widths[i]-4), ""), "\n")...)
			}
			height = max(height, len(wrapped[i])+2)
		}
		row := make([]string, height)
		for i, g := range groups {
			panel := make([]string, height)
			if styled {
				panel = overviewPanel(g.title, wrapped[i], widths[i], height)
			} else {
				panel[0] = g.title
				for j, fact := range wrapped[i] {
					panel[j+1] = g.title + " · " + fact
				}
			}
			for j := range row {
				if i > 0 {
					row[j] += " "
				}
				row[j] += panel[j]
			}
		}
		out = append(out, row...)
	}
	return out
}
func (m operatorModel) serviceOverviewPanels(width int) []string {
	return m.serviceOverviewContent(width)
}
func serviceOverviewHeadingLine(line string) bool {
	switch strings.TrimSpace(ansi.Strip(line)) {
	case "Service overview", "Endpoints & dependencies", "Actions", "Recent logs":
		return true
	}
	return false
}

func trimOrphanOverviewHeading(lines []string) []string {
	last := len(lines) - 1
	for last >= 0 && strings.TrimSpace(ansi.Strip(lines[last])) == "" {
		last--
	}
	if last < 0 || !serviceOverviewHeadingLine(lines[last]) {
		return lines
	}
	lines = lines[:last]
	for len(lines) > 0 && strings.TrimSpace(ansi.Strip(lines[len(lines)-1])) == "" {
		lines = lines[:len(lines)-1]
	}
	return lines
}

func (m operatorModel) serviceOverviewBody(width, height int) []string {
	rows := m.serviceOverviewPanels(width)
	wrapped := []string{}
	for _, row := range rows {
		wrapped = append(wrapped, wrapServiceLine(row, width)...)
	}
	start := max(0, min(m.row, max(0, len(wrapped)-height)))
	end := min(len(wrapped), start+max(0, height))
	return append([]string(nil), trimOrphanOverviewHeading(wrapped[start:end])...)
}

func workspaceFacts(w operatorWorkspace) string {
	parts := []string{"version unavailable"}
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
	return m.overviewRows(max(1, m.width-4), false)
}
