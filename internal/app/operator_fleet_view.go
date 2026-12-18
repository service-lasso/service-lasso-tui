package app

import (
	"strings"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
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
	w, h := max(1, m.width), max(1, m.height)
	_, contentWidth, innerHeight := m.l1Dimensions(w, h)
	link := m.l1LinkState()
	hints, help := m.l1FooterHints(link)
	if m.discovery == nil {
		lines := m.l1ConnectingLines(stackLinkConnecting, contentWidth, nil)
		lines = append(lines, m.l1ExtraCenteredLines(contentWidth)...)
		content := m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame("Fleet", "", "Fleet", link, content, nil, false, hints, help, nil)
	}
	current := m.pageSelectionCurrent() && !m.formReadFailed()
	bindings := m.fleetBindings()
	if !current {
		bindings = nil
	}
	if m.loading || !current || m.observationDisplayBlocked() || len(bindings) == 0 {
		lines := m.l1CalmStateLines("Fleet", contentWidth, false)
		if len(bindings) == 0 && current && !m.loading && m.errorText == "" && !m.observationDisplayBlocked() {
			lines = append(lines, l1CenteredLine{Text: "No rows to display.", Style: operatorPlainStyle.Foreground(operatorMuted)})
		}
		if len(lines) == 0 {
			lines = append(lines, l1CenteredLine{Text: "No rows to display.", Style: operatorPlainStyle.Foreground(operatorMuted)})
		}
		content := m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame("Fleet", "", "Fleet", link, content, nil, false, hints, help, nil)
	}

	rows := make([][2]string, 0, len(bindings))
	for _, binding := range bindings {
		autostart := m.fleet != nil && m.fleet.Startup != nil && m.fleet.Startup.Autostart
		rows = append(rows, [2]string{fleetActionLabel(binding.ActionID, autostart), operatorReason(binding.Availability)})
	}
	body := append([]string{}, m.l1NoticeLines(contentWidth)...)
	body = append(body, m.l1OperationLines(contentWidth)...)
	seps := map[int]ui.ServiceSeparator{}
	seps[len(body)] = ui.ServiceSeparator{Title: "Fleet actions · runtime scope"}
	body = append(body, "")

	labelWidth := len("ACTION")
	for _, row := range rows {
		labelWidth = max(labelWidth, ansi.StringWidth(row[0]))
	}
	labelWidth = min(labelWidth, max(12, contentWidth-12))
	stateWidth := max(8, contentWidth-3-labelWidth)
	headerStyle := operatorPlainStyle.Foreground(operatorMuted).Bold(true)
	header := "  " + stackPad(headerStyle, "ACTION", labelWidth) + " " + stackPad(headerStyle, "STATE", stateWidth)
	body = append(body, header)
	for i, row := range rows {
		prefix := "  "
		style := operatorPlainStyle
		if i == m.row && m.focus == 1 && !m.railFocused {
			prefix = "> "
			style = operatorPlainStyle.Background(operatorFocusBG)
		}
		line := operatorRender(style, prefix) +
			stackPad(style, row[0], labelWidth) +
			operatorRender(style, " ") +
			stackPad(style.Foreground(operatorMuted), row[1], stateWidth)
		body = append(body, line)
	}

	seps[len(body)] = ui.ServiceSeparator{Title: "Selected action · inspector"}
	body = append(body, "")
	inspector := []string{"Select a runtime action to inspect its scope and effect.", "No action is executed by selection."}
	if m.row >= 0 && m.row < len(bindings) {
		binding := bindings[m.row]
		autostart := m.fleet != nil && m.fleet.Startup != nil && m.fleet.Startup.Autostart
		inspector = []string{
			"Action: " + fleetActionLabel(binding.ActionID, autostart),
			"Scope: runtime",
			"Availability: " + operatorReason(binding.Availability),
			"Effect: " + fleetActionEffect(binding.ActionID),
			"Enter opens L2 review · preview before execute",
			"Core typed phrase required before one execution.",
		}
	}
	muted := operatorPlainStyle.Foreground(operatorMuted)
	for _, line := range inspector {
		for _, wrapped := range wrapPlainWords(operatorText(line), max(1, contentWidth-1)) {
			body = append(body, operatorRender(muted, " "+wrapped))
		}
	}
	for len(body) < innerHeight {
		body = append(body, operatorRender(operatorPlainStyle, strings.Repeat(" ", contentWidth)))
	}
	if len(body) > innerHeight {
		body = body[:innerHeight]
	}
	return m.renderL1Frame("Fleet", "", "Fleet", link, body, seps, m.focus == 1 && !m.railFocused, hints, help, nil)
}
