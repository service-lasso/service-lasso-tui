package app

import (
	"fmt"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

func (m operatorModel) useServiceDetailsView() bool {
	return m.journey == "detail" && m.focus == 1 &&
		m.width >= operatorStackMinWidth && m.height >= operatorStackMinHeight &&
		m.detail != nil && m.detail.Summary.ServiceID == m.service &&
		m.pageSelectionCurrent() && !m.formReadFailed() && !m.loading &&
		m.errorText == "" && m.warning == "" && m.custodyWarning == "" &&
		m.terminalRefreshWarning == "" && len(m.fieldErrors) == 0 &&
		!m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired &&
		m.operation == nil
}

func (m *operatorModel) openDetailJourney(journey string) tea.Cmd {
	if !m.useServiceDetailsView() {
		return nil
	}
	m.stopLogFollow()
	m.rememberJourneyPosition()
	m.invalidate()
	m.journey = journey
	m.restoreJourneyPosition()
	return m.load(nil)
}

func detailObservation(value string) string {
	if value == "" {
		return "unknown"
	}
	return operatorText(strings.ReplaceAll(value, "_", " "))
}

func (m operatorModel) operatorServiceDetailsView() string {
	const inset = 2
	width := m.width - inset*2
	detail := m.detail
	service := detail.Summary
	title := operatorText(service.ServiceID)
	if service.DisplayName != "" && service.DisplayName != service.ServiceID {
		title = operatorText(service.DisplayName) + "  ·  " + title
	}
	lines := []string{
		m.operatorConnectionHeader(width),
		m.operatorTabs(width),
		operatorRender(operatorBandStyle.Bold(true).Foreground(operatorTeal), padLine(" Service details", width)),
		operatorRender(operatorBaseStyle.Bold(true), padLine(" "+title, width)),
	}
	if service.Description != "" {
		description := strings.Split(ansi.Wordwrap(operatorText(service.Description), width-2, ""), "\n")
		for index, line := range description {
			if index == 2 && len(description) > 3 {
				line = ansi.Truncate(line, width-3, "") + "…"
			}
			lines = append(lines, operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" "+line, width)))
			if index == 2 {
				break
			}
		}
	}

	tabs := []string{"1 Overview", "2 Dependencies", "3 Endpoints"}
	tab := m.detailTab
	if tab < 0 || tab >= len(tabs) {
		tab = 0
	}
	tabs[tab] = operatorRender(operatorFocusStyle, "["+tabs[tab]+"]")
	lines = append(lines, operatorRender(operatorBaseStyle, padLine(" "+strings.Join(tabs, "   "), width)))

	bodyHeight := m.height - len(lines) - 1
	if tab == 0 {
		leftWidth := width/2 - 1
		rightWidth := width - leftWidth - 1
		lifecycle := operatorPane("STATUS", []string{
			"Process     " + operatorText(stackRunningLabel(service.Running)),
			"Health      " + detailObservation(service.HealthStatus),
			"Updates     " + detailObservation(service.UpdateStatus),
		}, leftWidth, bodyHeight, -1, stackStatusColor(service))
		preparation := operatorPane("PREPARATION", []string{
			"Installed   " + detailObservation(service.Installed),
			"Configured  " + detailObservation(service.Configured),
			"Role        " + detailObservation(detail.Provider.Role),
			"Provider    " + operatorReason(detail.Provider.Availability),
		}, rightWidth, bodyHeight, -1, operatorMuted)
		for index, left := range lifecycle {
			lines = append(lines, left+" "+preparation[index])
		}
	} else {
		lines = append(lines, m.serviceDetailsList(tab, width, bodyHeight)...)
	}

	keys := [][2]string{{"1/2/3", "Tabs"}, {"a", "Actions"}, {"L", "Reload"}, {"d", "Remove"}, {"l", "Logs"}, {"t", "Terminal"}, {"R", "Recovery"}, {"Tab", "Views"}, {"r", "Refresh"}, {"?", "Help"}, {"q", "Quit"}}
	lines = append(lines, padLine(stackKeycaps(width, keys), width))
	gutter := operatorRender(operatorCanvasStyle, strings.Repeat(" ", inset))
	for index, line := range lines {
		lines[index] = gutter + padLine(line, width) + gutter
	}
	return strings.Join(lines, "\n")
}

func (m operatorModel) serviceDetailsList(tab, width, height int) []string {
	rows := m.rowLines()[1:] // The shared keyboard row model reserves row zero for the tabs.
	visible := height - 1
	selected := m.row - 1
	start := operatorVisibleStart(selected, len(rows), visible)
	end := min(start+visible, len(rows))
	content := make([]string, 0, end-start)
	for index, row := range rows[start:end] {
		marker := "  "
		if start+index == selected {
			marker = "> "
		}
		content = append(content, marker+operatorText(row))
	}
	title := "DEPENDENCIES"
	if tab == 2 {
		title = "ENDPOINTS"
	}
	if len(rows) > visible {
		title += fmt.Sprintf("  %d–%d of %d · ↑↓ Scroll", start+1, end, len(rows))
	}
	return operatorPane(title, content, width, height, selected-start, operatorMuted)
}
