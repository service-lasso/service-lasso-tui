package app

import (
	"strings"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m operatorModel) workspaceServiceHeader(service api.OperatorService, width int) []string {
	w := m.workspace
	if !workspaceRuntimeRetained(w, m.ticket(), service, m.observationTime()) {
		w = operatorWorkspace{}
	}
	state := "? UNKNOWN"
	switch service.Running {
	case "yes":
		state = "● RUNNING"
	case "no":
		state = "■ STOPPED"
	}
	if service.Running == "yes" && service.HealthStatus == "unhealthy" {
		state = "▲ DEGRADED"
	}
	state += " · " + detailObservation(service.HealthStatus)
	inside := max(1, width-4)
	identity := "SERVICE  " + operatorText(service.ServiceID) + " · " + serviceLabelObservation(service.DisplayName)
	left := max(1, inside-ansi.StringWidth(state)-1)
	first := padLine(ansi.Truncate(identity, left, ""), left) + " " + state
	second := serviceLabelObservation(service.Description)
	if current := m.currentWorkspace(); current.HeaderOnly {
		if current.HeaderError != "" {
			second = "Header · " + operatorText(current.HeaderError)
		} else if current.InFlight && current.Header == nil {
			second = "Reading service summary…"
		}
	}
	if facts := workspaceFacts(w); facts != "" {
		available := max(0, inside-ansi.StringWidth(facts)-1)
		second = padLine(ansi.Truncate(second, available, ""), available) + " " + facts
	}
	return []string{"┌" + strings.Repeat("─", max(0, width-2)) + "┐", "│ " + padLine(first, inside) + " │", "│ " + padLine(second, inside) + " │", "└" + strings.Repeat("─", max(0, width-2)) + "┘"}
}

func workspaceCheckTrend(checks *api.OperatorServiceChecks) string {
	if checks == nil || len(checks.Samples) == 0 {
		return ""
	}
	var out strings.Builder
	for _, sample := range checks.Samples[max(0, len(checks.Samples)-8):] {
		if sample.Passed {
			out.WriteString("█")
		} else {
			out.WriteString("▁")
		}
	}
	return out.String()
}
func stackLatencyMini(checks stackServiceChecks, status string, width int) string {
	if status != "" || len(checks.observation.Samples) == 0 {
		return strings.Repeat("·", width)
	}
	samples := checks.observation.Samples
	maxDuration := int64(1)
	for _, sample := range samples {
		maxDuration = max(maxDuration, sample.DurationMS)
	}
	blocks := []rune("▁▂▃▄▅▆▇█")
	var out strings.Builder
	for _, sample := range samples[max(0, len(samples)-width):] {
		out.WriteRune(blocks[min(7, int(float64(sample.DurationMS)/float64(maxDuration)*7))])
	}
	return padLine(out.String(), width)
}
