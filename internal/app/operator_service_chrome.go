package app

import (
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"time"
)

func (m operatorModel) serviceSectionChrome() bool {
	return m.service != "" && m.navigationLevel() == 2
}

// Header observations belong to the selected identity, never a previously read service.
func (m operatorModel) serviceHeader(width int) []string {
	service := api.OperatorService{ServiceID: m.service}
	overview, admitted := m.pageSelections["overview"]
	if admitted && overview.Epoch == m.epoch && overview.Binding == m.binding && m.services.Snapshot != "" && !m.services.Stale && !operatorSnapshotExpired(m.services.Expiry, time.Now()) {
		for _, row := range m.services.Rows {
			if row.ServiceID == m.service {
				service = row
				break
			}
		}
	}
	detail, detailAdmitted := m.pageSelections["detail"]
	failed, failedDetail := m.failedFormSelections["detail"]
	if detailAdmitted && detail.Epoch == m.epoch && detail.Binding == m.binding && detail.Service == m.service && !(failedDetail && failed == detail) && m.detail != nil && m.detail.Summary.ServiceID == m.service {
		service = m.detail.Summary
	}
	workspace := m.currentWorkspace()
	if workspace.HeaderOnly {
		if workspace.Header != nil && workspace.Header.Summary.ServiceID == m.service {
			service = workspace.Header.Summary
		}
		if workspace.HeaderError != "" || workspace.InFlight && workspace.Header == nil {
			service = api.OperatorService{ServiceID: m.service}
		}
	}
	return m.workspaceServiceHeader(service, width)
}

func (m operatorModel) serviceSectionRows(width int) []string {
	var rows []string
	for group, keys := range [][]string{{"o", "a", "l", "c", "b", "s", "u", "t", "r"}, {"d", "e", "v", "h", "i", "m", "p", "k"}} {
		line := ""
		if group == 1 {
			line = "more:"
		}
		for _, key := range keys {
			for _, section := range operatorServiceSections {
				if section.Key != key {
					continue
				}
				label := section.Label
				token := key + " " + label
				if m.navigationSectionCurrent(section) {
					token = "[" + token + "]"
				}
				if ansi.StringWidth(line)+2+ansi.StringWidth(token) > width {
					rows = append(rows, line)
					line = ""
				}
				if line != "" {
					line += "  "
				}
				line += token
			}
		}
		rows = append(rows, line)
	}
	return rows
}
func (m operatorModel) serviceChrome(width int) []string {
	lines := []string{m.navigationBreadcrumb()}
	lines = append(lines, m.serviceSectionRows(width)...)
	return append(lines, m.serviceHeader(width)...)
}

// Dedicated renderers use the same row roles as the ordinary shell.
func (m operatorModel) styledServiceChrome(width int) []string {
	lines := m.serviceChrome(width)
	for i, line := range lines {
		style := operatorBaseStyle
		if i == 0 {
			style = operatorBandStyle.Bold(true).Foreground(operatorTeal)
		} else if i <= len(m.serviceSectionRows(width)) {
			style = operatorBandStyle
		}
		lines[i] = operatorRender(style, padLine(line, width))
	}
	return lines
}

func serviceLabelObservation(value string) string {
	if value == "" {
		return "unknown"
	}
	return operatorText(value)
}
