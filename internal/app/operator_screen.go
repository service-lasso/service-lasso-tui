package app

import (
	"fmt"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
	"strings"
	"time"
)

var operatorASCII bool

func SetOperatorASCII(enabled bool) { operatorASCII = enabled }
func operatorUITheme() ui.Theme {
	return ui.Theme{Bg: operatorCanvas, Panel: operatorSurface, Border: operatorMuted, Text: operatorTextColor, Muted: operatorMuted, Accent: operatorTeal, OK: operatorGreen, Warn: operatorAmber, Danger: operatorCoral, Info: operatorTeal, Selection: operatorFocusBG, Mono: !tuiColorEnabled(), ASCII: operatorASCII}
}

// renderScreen is the only final compositor. Read status is supplied as text by
// the read owner; rendering cannot manufacture a receipt or claim live state.
func (m operatorModel) renderScreen(screen ui.Screen) string {
	if operatorASCII {
		replacer := strings.NewReplacer("╭", "+", "╮", "+", "╰", "+", "╯", "+", "┌", "+", "┐", "+", "└", "+", "┘", "─", "-", "│", "|", "●", "*", "○", "o", "▲", "!", "■", "#", "✕", "x", "◌", "o", "▏", "|")
		screen.Header = replacer.Replace(screen.Header)
		screen.Breadcrumb = replacer.Replace(screen.Breadcrumb)
		for _, rows := range [][]string{screen.Tabs, screen.SubTabs, screen.Body, screen.ContextFooter, screen.GlobalFooter} {
			for i := range rows {
				rows[i] = replacer.Replace(rows[i])
			}
		}
	}
	return (ui.Shell{Width: m.width, Height: m.height, Theme: operatorUITheme()}).Render(screen)
}

func (m operatorModel) rowColumnWidths() (int, int, int, int) {
	width := max(20, m.width-8)
	name := max(10, width/4)
	typ := max(8, width/7)
	state := max(12, width/4)
	return name, max(8, width-name-typ-state-3), typ, state
}
func (m operatorModel) configFieldRow(f api.OperatorField) string {
	a, b, c, d := m.rowColumnWidths()
	state := operatorReason(f.Availability)
	if f.Readonly {
		state += " · read-only"
	}
	return ui.Fit(operatorText(f.Selector), a) + " " + ui.Fit(strings.TrimPrefix(operatorConfigValue(f), " = "), b) + " " + ui.Fit(f.Type, c) + " " + ui.Fit(state, d)
}
func (m operatorModel) inboxRow(r api.OperatorInboxRow) string {
	width := max(20, m.width-8)
	source := max(10, width/6)
	state := max(12, width/5)
	return ui.Fit(operatorText(r.CreatedAt), 20) + " " + ui.Fit(operatorText(r.Source+"/"+r.ServiceID), source) + " " + ui.Fit(operatorText(r.Summary), max(8, width-20-source-state-3)) + " " + ui.Fit(r.Status+"/"+r.Visibility, state)
}
func (m operatorModel) structuredRowsHeading() string {
	switch m.journey {
	case "config":
		if m.configTab == 0 {
			a, b, c, d := m.rowColumnWidths()
			return "  " + ui.Fit("NAME", a) + " " + ui.Fit("VALUE", b) + " " + ui.Fit("TYPE", c) + " " + ui.Fit("STATE", d)
		}
	case "inbox":
		width := max(20, m.width-8)
		source := max(10, width/6)
		state := max(12, width/5)
		return "  " + ui.Fit("TIME", 20) + " " + ui.Fit("SOURCE", source) + " " + ui.Fit("MESSAGE", max(8, width-20-source-state-3)) + " " + ui.Fit("STATE", state)
	}
	return ""
}

// rootTabRows wraps complete tokens, preserving every root and peer even at
// 80 columns. The binding owner alone defines which destinations exist.
func (m operatorModel) rootTabRows(width int) []string {
	labels := make([]string, len(operatorRootLabels))
	for i, label := range operatorRootLabels {
		labels[i] = fmt.Sprintf("%d %s", i+1, label)
	}
	rows := ui.Tabs(labels, operatorRoot(m.journey), width)
	peers := m.navigationPeers()
	if len(peers) > 1 {
		labels = nil
		selected := 0
		for i, p := range peers {
			labels = append(labels, p.Label)
			if m.navigationSectionCurrent(p) {
				selected = i
			}
		}
		peerRows := ui.Tabs(labels, selected, max(1, width-16))
		for i := range peerRows {
			prefix := "                "
			if i == 0 {
				prefix = "[ / ] sub-tabs: "
			}
			rows = append(rows, prefix+peerRows[i])
		}
	}
	return rows
}

func (m operatorModel) screenMinimumNotice() string {
	if ui.Breakpoint(m.width, m.height) == 0 {
		return "Enlarge terminal to at least 80×24 · current " + fmt.Sprintf("%d×%d", m.width, m.height)
	}
	return ""
}
func boundedScreenRows(rows []string, width int) []string {
	for i := range rows {
		rows[i] = ansi.Truncate(rows[i], max(1, width), "")
	}
	return rows
}

func (m operatorModel) stackReadLabel(now time.Time) string {
	status := "OBSERVED"
	switch {
	case m.errorText != "":
		status = "READ FAILED"
	case m.loading:
		status = "READING"
	case m.services.Stale || operatorSnapshotExpired(m.services.Expiry, now):
		status = "STALE"
	case m.overviewPaused:
		status = "PAUSED"
	case m.overviewMonitorEligible() && !m.overviewObservedAt.IsZero() && !now.Before(m.overviewObservedAt) && now.Sub(m.overviewObservedAt) <= 2*overviewRefreshInterval:
		status = "LIVE"
	}
	return status + " · " + m.overviewReadAge(now)
}

// overlayScreen presents opaque, already safety-selected overlay content. The
// overlay owner retains all key resolution, scrolling and state transitions.
func (m operatorModel) overlayScreen(title string, content []string) string {
	width := max(1, m.width)
	footers := m.shellFooterLines()
	budget := max(0, m.height-2-len(footers))
	body := boundedScreenRows(content, width)
	if m.height >= 24 {
		body = (ui.Panel{Title: title, Lines: body, Width: width, Height: budget, Theme: operatorUITheme()}).Render()
	}
	return m.renderScreen(ui.Screen{Header: m.operatorConnectionHeader(width), Breadcrumb: m.navigationBreadcrumb() + " · " + title, Body: body, ContextFooter: footers})
}
