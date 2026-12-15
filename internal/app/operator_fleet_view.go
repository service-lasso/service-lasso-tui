package app

import (
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
	"strings"
)

func (m operatorModel) fleetDashboardReady() bool {
	return m.journey == "fleet" && m.navigationLevel() == 1 && m.focus == 1 && m.width >= 80 && m.height >= 24 && !m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired && m.operation == nil && m.warning == "" && m.custodyWarning == "" && m.terminalRefreshWarning == "" && len(m.fieldErrors) == 0 && m.cancelReviewID == ""
}
func fleetActionEffect(action string) string {
	switch action {
	case api.OperatorStartAll:
		return "Start eligible services in dependency order."
	case api.OperatorStopAll:
		return "Stop runtime services in reverse dependency order."
	case api.OperatorReload:
		return "Reload runtime service definitions through Core."
	case api.OperatorSetAutostart:
		return "Change automatic startup for this runtime."
	}
	return "Core-owned runtime action."
}

// The Fleet list is the exact fleetBindings selection model. The inspector is
// read-only explanation; Enter still enters the existing guarded L2 workflow.
func (m operatorModel) operatorFleetView() string {
	width := m.width
	theme := operatorUITheme()
	tabs := m.rootTabRows(width)
	footer := m.shellFooterLines()
	height := m.height - 2 - len(tabs) - len(footer)
	current := m.pageSelectionCurrent() && !m.formReadFailed()
	bindings := m.fleetBindings()
	if !m.pageSelectionCurrent() {
		bindings = nil
	}
	rows := [][]string{}
	for _, binding := range bindings {
		autostart := m.fleet.Startup != nil && m.fleet.Startup.Autostart
		rows = append(rows, []string{fleetActionLabel(binding.ActionID, autostart), operatorReason(binding.Availability)})
	}
	status := "Runtime · No read loaded for this selection"
	if current && m.fleet != nil {
		status = "Runtime · Core-owned availability · " + operatorReason(m.fleet.Availability)
	}
	if m.loading {
		status = "Loading... · " + status
	}
	if m.errorText != "" {
		status = "Error: " + m.errorText + " · retained observation"
	}
	panelHeight := max(4, height-1)
	leftWidth := width
	if width >= 120 {
		leftWidth = width*58/100 - 1
	} else {
		panelHeight = min(8, max(5, height/2))
	}
	actionWidth := len("ACTION")
	for _, row := range rows {
		actionWidth = max(actionWidth, ansi.StringWidth(row[0]))
	}
	actionWidth = min(actionWidth, max(20, (leftWidth-7)/2))
	stateWidth := max(8, leftWidth-7-actionWidth)
	table := ui.Table{Columns: []ui.Column{{Name: "ACTION", Width: actionWidth}, {Name: "STATE", Width: stateWidth}}, Rows: rows, Selected: m.row, Width: leftWidth - 4, Height: panelHeight - 2, Theme: theme}

	list := (ui.Panel{Title: "Fleet actions · runtime scope", Lines: table.Render(), Width: leftWidth, Height: panelHeight, Theme: theme}).Render()
	inspector := []string{"Select a runtime action to inspect its scope and effect.", "No action is executed by selection."}
	if m.row >= 0 && m.row < len(bindings) {
		binding := bindings[m.row]
		autostart := m.fleet.Startup != nil && m.fleet.Startup.Autostart
		inspector = []string{"Action: " + fleetActionLabel(binding.ActionID, autostart), "Scope: runtime", "Availability: " + operatorReason(binding.Availability), "Effect: " + fleetActionEffect(binding.ActionID), "Enter opens L2 review · preview before execute", "Core typed phrase required before one execution."}
	}
	rightWidth := width
	rightHeight := max(4, height-1-panelHeight)
	if width >= 120 {
		rightWidth = width - leftWidth - 1
		rightHeight = panelHeight
	}
	wrapped := []string{}
	for _, line := range inspector {
		wrapped = append(wrapped, strings.Split(ansi.Wordwrap(operatorText(line), max(1, rightWidth-4), ""), "\n")...)
	}
	detail := (ui.Panel{Title: "Selected action · inspector", Lines: wrapped, Width: rightWidth, Height: rightHeight, Theme: theme}).Render()
	body := []string{ui.Toast(status, width, theme)}
	body = append(body, ui.SplitColumns(list, detail, width, leftWidth)...)
	screen := ui.Screen{Header: m.operatorConnectionHeader(width), Breadcrumb: m.navigationBreadcrumb(), Tabs: tabs, Body: body}
	if len(footer) > 0 {
		screen.ContextFooter = footer[:len(footer)-1]
		screen.GlobalFooter = footer[len(footer)-1:]
	}
	return m.renderScreen(screen)
}
