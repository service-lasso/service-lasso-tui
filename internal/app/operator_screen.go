package app

import (
	"fmt"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
	"net/url"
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
	screen.Body = m.insertKeysNotice(screen.Body)
	if !screen.LiteralBody && m.navigationLevel() < 3 && !m.helpOpen && !m.settingsOpen && m.palette == nil {
		if m.observationDisplayBlocked() && m.journey != "metadata" {
			notice := m.errorText
			if notice == "" {
				notice = "Current read unavailable; refresh or reconnect to re-establish this view."
			}
			screen.Body = []string{operatorText(notice)}
			screen.BodyState = ui.ObservationUnknown
		} else if m.observationRetained(m.observationTime()) {
			screen.BodyState = ui.ObservationRetained
		}
	}

	if notice := m.screenMinimumNotice(); notice != "" && m.height >= 18 {
		for i := len(screen.Body) - 1; i >= 0; i-- {
			if strings.TrimSpace(ansi.Strip(screen.Body[i])) == "" {
				screen.Body[i] = operatorText(notice)
				break
			}
		}
	}
	if operatorASCII {
		replacer := strings.NewReplacer("├", "+", "┬", "+", "┴", "+", "┤", "+", "┼", "+", "▸", ">", "↻", "~", "↪", ">", "╭", "+", "╮", "+", "╰", "+", "╯", "+", "┌", "+", "┐", "+", "└", "+", "┘", "+", "─", "-", "│", "|", "●", "*", "○", "o", "▲", "!", "■", "#", "✕", "x", "◌", "o", "▏", "|", "━", "-", "▌", "|", "█", "#", "▁", "_", "▂", "_", "▃", "_", "▄", "#", "▅", "#", "▆", "#", "▇", "#", "←", "<", "→", ">", "↑", "^", "↓", "v", "−", "-", "—", "-", "–", "-", "·", ".", "×", "x")
		screen.Header = replacer.Replace(screen.Header)
		screen.Breadcrumb = replacer.Replace(screen.Breadcrumb)
		groups := [][]string{screen.Tabs, screen.SubTabs, screen.ContextFooter, screen.GlobalFooter}
		if !screen.LiteralBody {
			groups = append(groups, screen.Body)
		}
		for _, rows := range groups {
			for i := range rows {
				rows[i] = replacer.Replace(rows[i])
			}
		}
		if screen.Service != nil {
			service := *screen.Service
			service.Header = replacer.Replace(service.Header)
			service.Title = replacer.Replace(service.Title)
			service.Subtitle = replacer.Replace(service.Subtitle)
			service.Badge = replacer.Replace(service.Badge)
			service.FooterHelp = replacer.Replace(service.FooterHelp)
			for i := range service.FooterLines {
				service.FooterLines[i] = replacer.Replace(service.FooterLines[i])
			}
			for i := range service.FooterGroups {
				service.FooterGroups[i] = replacer.Replace(service.FooterGroups[i])
			}
			for i := range service.Rail {
				service.Rail[i].Key = replacer.Replace(service.Rail[i].Key)
				service.Rail[i].Label = replacer.Replace(service.Rail[i].Label)
			}
			screen.Service = &service
		}
	}
	if screen.Service != nil {
		service := *screen.Service
		service.Width, service.Height = m.width, m.height
		service.Theme = operatorUITheme()
		service.Content = screen.Body
		service.Retained = screen.BodyState == ui.ObservationRetained
		lines := service.Render()
		return strings.Join(lines, "\n")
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
	case "variables":
		if m.variableCopyNotice != "" {
			return m.variableCopyNotice
		}
		return "RESOLVED/TEMPLATE, visibility, source, value: not reported by Core"
	case "security":
		columns := m.securityColumns()
		return "  " + ui.Fit(columns[0].Name, columns[0].Width) + " " + columns[1].Name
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
		if len(rows) == 1 && len(peerRows) == 1 {
			peer := "[/] " + peerRows[0]
			if ansi.StringWidth(rows[0])+2+ansi.StringWidth(peer) <= width {
				rows[0] = ui.Fit(rows[0], width-ansi.StringWidth(peer)) + peer
				return rows
			}
		}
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
	return m.overviewReadAge(now)
}

// overlayScreen presents opaque, already safety-selected overlay content. The
// overlay owner retains all key resolution, scrolling and state transitions.
func (m operatorModel) overlayFooterParts() ([]string, []string) {
	width := max(1, m.width)
	context := operatorWrapHints(m.bindings().ForScope(m.keyScope()).Footer(m, false), width)
	return context, operatorWrapHints(m.operatorGlobalHints(), width)
}
func (m operatorModel) overlayBodyWidth() int {
	width := m.width
	if m.height >= 24 {
		width -= 2
	}
	return max(1, width)
}
func (m operatorModel) overlayContentHeight() int {
	context, global := m.overlayFooterParts()
	height := m.height - 2 - len(context) - len(global)
	if m.height >= 24 {
		height -= 2
	}
	return max(1, height)
}
func (m operatorModel) overlayScreen(title string, content []string) string {
	width := max(1, m.width)
	context, global := m.overlayFooterParts()
	budget := max(0, m.height-2-len(context)-len(global))
	body := boundedScreenRows(content, m.overlayBodyWidth())
	if m.height >= 24 {
		body = (ui.Panel{Title: title, Lines: body, Width: width, Height: budget, Theme: operatorUITheme()}).Render()
	}
	return m.renderScreen(ui.Screen{Header: m.operatorConnectionHeader(width), Breadcrumb: m.navigationBreadcrumb() + " · " + title, Body: body, ContextFooter: context, GlobalFooter: global})
}

// composeReadScreen accepts positions from the owning renderer, never inferred
// from literal runtime output. Dedicated bodies share exactly the same chrome.
func (m operatorModel) composeReadScreen(lines []string, tabs, footerCount int) string {
	if len(lines) < 2+tabs+footerCount {
		return m.renderScreen(ui.Screen{Body: lines})
	}
	end := len(lines) - footerCount
	screen := ui.Screen{Header: lines[0], Breadcrumb: lines[1], Tabs: lines[2 : 2+tabs], Body: lines[2+tabs : end]}
	if footerCount > 0 {
		screen.ContextFooter = lines[end : len(lines)-1]
		screen.GlobalFooter = lines[len(lines)-1:]
	}
	return m.renderScreen(screen)
}

// Semantic rows stay complete for inspection and reducer selection. Column
// truncation is presentation only and never rewrites canonical row content.
func (m operatorModel) presentRow(index int, original string) string {
	if m.focus != 1 || !m.pageSelectionCurrent() || m.navigationItem != "" {
		return original
	}
	switch m.journey {
	case "config":
		if m.configTab == 0 && m.config != nil && index >= 0 && index < len(m.config.Fields) {
			return m.configFieldRow(m.config.Fields[index])
		}
	case "inbox":
		if index >= 0 && index < len(m.inbox.Rows) {
			return m.inboxRow(m.inbox.Rows[index])
		}
	}
	return original
}

func (m operatorModel) headerIdentity() (string, string, string) {
	origin, actor, inbox := "", "?", "?"
	if metadata, ok := m.connections.(interface{ CurrentProfile() api.ConnectionProfile }); ok {
		if parsed, err := url.Parse(metadata.CurrentProfile().URL); err == nil {
			origin = operatorText(parsed.Host)
		}
	}
	if selected, ok := m.pageSelections["security"]; ok && selected.Epoch == m.epoch && selected.Binding == m.binding && !m.security.Stale && !operatorSnapshotExpired(m.security.Expiry, time.Now()) {
		for _, row := range m.security.Rows {
			if row.Actor != nil {
				actor = operatorText(row.Actor.ActorKind)
				break
			}
		}
	}
	inbox = m.fleetInboxLabel()
	return origin, actor, inbox
}
