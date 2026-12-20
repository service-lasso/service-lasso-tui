package app

import (
	"fmt"
	"time"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const operatorStackMinWidth, operatorStackMinHeight = 60, 18

var stackShortcuts = [...]struct{ label, journey string }{
	{"Services", "detail"},
	{"Operations", "history"},
	{"Logs", "logs"},
}

// operatorStackView is strictly a presentation of the admitted overview page.
// All selection consumers use overviewServices in its original order.
func (m operatorModel) operatorStackView() string {
	return m.stackScreenView()
}

func (m operatorModel) stackHeader(width int, state, age string, current bool, now time.Time) []string {
	rightWidth := min(46, width/2)
	leftWidth := width - rightWidth
	left := operatorRender(operatorBrandStyle, " SL ") + operatorRender(operatorBandStyle.Bold(true), padLine(" Service Lasso  operator/v2", leftWidth-4))
	status, color := "CONNECTING", operatorMuted
	switch {
	case m.errorText != "":
		status, color = "READ FAILED", operatorCoral
	case m.loading:
		status, color = "READING", operatorTeal
	case !current && m.discovery != nil:
		status = "API CONNECTED"
	case !current:
	case m.services.Stale || operatorSnapshotExpired(m.services.Expiry, now):
		status, color = "STALE", operatorAmber
	case m.overviewPaused:
		status, color = "PAUSED", operatorAmber
	case m.overviewMonitorEligible() && !m.overviewObservedAt.IsZero() && !now.Before(m.overviewObservedAt) && now.Sub(m.overviewObservedAt) <= 2*overviewRefreshInterval:
		status, color = "LIVE", operatorGreen
	default:
		status = "OBSERVED"
	}
	profile := operatorText(m.connection)
	if profile == "" {
		profile = "default"
	}
	profile = ansi.Truncate(profile, min(20, leftWidth/3), "…")
	subtitle := operatorBandStyle.Foreground(operatorMuted)
	right := operatorRender(operatorBandStyle.Foreground(color).Bold(true), padLine(" ● "+status+" · "+age, rightWidth))
	return []string{
		left + right,
		operatorRender(subtitle, padLine("     "+profile+" · "+state, leftWidth)) +
			operatorRender(subtitle, padLine("   "+m.overviewMonitorMode(), rightWidth)),
	}
}

func stackNavigation(width int, hasService bool) string {
	line := operatorRender(operatorBrandStyle, " 1 [Stack] ")
	if hasService {
		for i, shortcut := range stackShortcuts {
			line += operatorRender(operatorCanvasStyle.Foreground(operatorMuted), fmt.Sprintf("  %d %s", i+2, shortcut.label))
		}
	}
	if width >= 78 {
		line += operatorRender(operatorCanvasStyle.Foreground(operatorMuted), "   1–6 Views · Tab panels")
	}
	return padLine(line, width)
}

func stackKeycaps(width int, keys [][2]string) string {
	line := ""
	for _, key := range keys {
		line += operatorRender(operatorBandStyle.Bold(true), " "+key[0]+" ")
		line += operatorRender(operatorBaseStyle.Foreground(operatorMuted), key[1]+"  ")
	}
	return line + operatorRender(operatorBaseStyle, padLine("", width-ansi.StringWidth(line)))
}

func stackStatusColor(s api.OperatorService) lipgloss.Color {
	if s.Running == "no" {
		return operatorCoral
	}
	if s.HealthStatus == "unhealthy" {
		return operatorAmber
	}
	if s.HealthStatus == "healthy" {
		return operatorGreen
	}
	return operatorMuted
}

func stackObservedStatus(s api.OperatorService) string {
	if s.Running == "no" {
		return "Stopped"
	}
	if s.HealthStatus == "unhealthy" {
		return "Degraded"
	}
	if s.HealthStatus == "healthy" {
		return "Healthy"
	}
	return stackRunningLabel(s.Running) + " / unknown"
}
func stackRunningLabel(value string) string {
	switch value {
	case "yes":
		return "Running"
	case "no":
		return "Stopped"
	default:
		return "Unknown"
	}
}
func operatorVisibleStart(row, count, visible int) int {
	if visible < 1 {
		return 0
	}
	start := row - visible + 1
	if start < 0 {
		start = 0
	}
	if limit := count - visible; limit >= 0 && start > limit {
		start = limit
	}
	if start >= count {
		return 0
	}
	return start
}
func operatorPane(title string, content []string, width, height, selected int, accent lipgloss.Color) []string {
	out := []string{operatorRender(operatorBandStyle.Bold(true).Foreground(accent), padLine(" "+title, width))}
	for i := 0; i < height-1; i++ {
		text := ""
		if i < len(content) {
			text = content[i]
		}
		style := operatorBaseStyle
		if i == selected {
			style = operatorFocusStyle
		}
		out = append(out, operatorRender(style, padLine(" "+text, width)))
	}
	return out
}
