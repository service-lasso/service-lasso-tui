package app

import (
	"fmt"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
)

func (m operatorModel) useServiceDetailsView() bool {
	return m.navigationLevel() == 2 && m.journey == "detail" && m.focus == 1 &&
		m.width >= operatorStackMinWidth && m.height >= operatorStackMinHeight &&
		m.detail != nil && m.detail.Summary.ServiceID == m.service &&
		m.pageSelectionCurrent() && (!m.formReadFailed() || m.observationCanRenderRetained()) && !m.loading &&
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
	lines := []string{m.operatorConnectionHeader(width)}
	lines = append(lines, m.styledServiceChrome(width)...)

	tab := m.detailTab

	footers := m.footerLines(width)
	bodyHeight := m.height - len(lines) - len(footers)
	if tab == 3 {
		lines = append(lines, operatorPane("TERMINAL", []string{"Enter opens a read-only managed terminal attachment."}, width, bodyHeight, -1, operatorTeal)...)
	} else if tab == 0 {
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

	lines = append(lines, footers...)
	gutter := operatorRender(operatorCanvasStyle, strings.Repeat(" ", inset))
	for index, line := range lines {
		lines[index] = gutter + padLine(line, width) + gutter
	}
	return m.composeReadScreen(lines, len(m.serviceSectionRows(width)), len(footers))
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
