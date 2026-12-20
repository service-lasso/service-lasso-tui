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
	width := m.serviceContentWidth()
	bodyHeight := m.serviceContentHeight()
	tab := m.detailTab
	var lines []string
	if tab == 0 {
		lines = m.serviceOverviewBody(width, bodyHeight)
	} else {
		lines = m.serviceDetailTabBody(tab, width, bodyHeight)
	}
	return m.renderServiceContent(lines)
}

func (m operatorModel) serviceDetailTabBody(tab, width, height int) []string {
	full := m.serviceDetailContent(width)
	wrapped := []string{}
	for _, line := range full {
		wrapped = append(wrapped, wrapServiceLine(line, width)...)
	}
	if len(wrapped) == 0 {
		return nil
	}
	start := max(0, min(m.row, max(0, len(wrapped)-height)))
	end := min(len(wrapped), start+height)
	out := append([]string(nil), wrapped[start:end]...)
	if len(wrapped) > height && len(out) > 0 {
		out[len(out)-1] = serviceDim(fmt.Sprintf("Rows %d–%d of %d · ↑↓ Scroll", start+1, end, len(wrapped)))
	}
	return out
}
