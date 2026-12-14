package app

import (
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
)

func (m operatorModel) serviceSectionChrome() bool {
	return m.service != "" && m.navigationLevel() == 2
}

// Header observations belong to the selected identity, never a previously read service.
func (m operatorModel) serviceHeader(width int) []string {
	service := api.OperatorService{ServiceID: m.service}
	for _, row := range m.services.Rows {
		if row.ServiceID == m.service {
			service = row
			break
		}
	}
	if m.detail != nil && m.detail.Summary.ServiceID == m.service {
		service = m.detail.Summary
	}
	name := detailObservation(service.DisplayName)
	state := "? UNKNOWN"
	switch service.Running {
	case "yes":
		state = "● RUNNING"
	case "no":
		state = "■ STOPPED"
	}
	if service.HealthStatus == "unhealthy" {
		state = "▲ DEGRADED"
	}
	state += " · " + detailObservation(service.HealthStatus)
	inside := max(1, width-4)
	identity := "SERVICE  " + operatorText(service.ServiceID) + " · " + name
	left := max(1, inside-ansi.StringWidth(state)-1)
	first := padLine(ansi.Truncate(identity, left, ""), left) + " " + state
	description := detailObservation(service.Description)
	return []string{"┌" + strings.Repeat("─", max(0, width-2)) + "┐", "│ " + padLine(first, inside) + " │", "│ " + padLine(description, inside) + " │", "└" + strings.Repeat("─", max(0, width-2)) + "┘"}
}

func (m operatorModel) serviceSectionRows(width int) []string {
	var rows []string
	for group, keys := range [][]string{{"o", "a", "l", "c", "s", "u", "t", "R", "d"}, {"B", "D", "v", "p", "I", "H", "m"}} {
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
	lines := m.serviceHeader(width)
	lines = append(lines, m.navigationBreadcrumb())
	return append(lines, m.serviceSectionRows(width)...)
}
