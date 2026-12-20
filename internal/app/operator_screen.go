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
		replacer := strings.NewReplacer("├", "+", "┬", "+", "┴", "+", "┤", "+", "┼", "+", "▸", ">", "▾", "v", "↻", "~", "↪", ">", "╭", "+", "╮", "+", "╰", "+", "╯", "+", "┌", "+", "┐", "+", "└", "+", "┘", "+", "─", "-", "│", "|", "●", "*", "○", "o", "▲", "!", "■", "#", "✕", "x", "◌", "o", "▏", "|", "━", "-", "▌", "|", "█", "#", "▁", "_", "▂", "_", "▃", "_", "▄", "#", "▅", "#", "▆", "#", "▇", "#", "←", "<", "→", ">", "↑", "^", "↓", "v", "−", "-", "—", "-", "–", "-", "·", ".", "×", "x")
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
			service.TopLeft = replacer.Replace(service.TopLeft)
			service.TopRight = replacer.Replace(service.TopRight)
			for i := range service.FooterLines {
				service.FooterLines[i] = replacer.Replace(service.FooterLines[i])
			}
			for i := range service.FooterGroups {
				service.FooterGroups[i] = replacer.Replace(service.FooterGroups[i])
			}
			for i := range service.Notice {
				service.Notice[i] = replacer.Replace(service.Notice[i])
			}
			for i := range service.Content {
				service.Content[i] = replacer.Replace(service.Content[i])
			}
			if len(service.Separators) > 0 {
				separators := make(map[int]ui.ServiceSeparator, len(service.Separators))
				for row, spec := range service.Separators {
					spec.Title = replacer.Replace(spec.Title)
					separators[row] = spec
				}
				service.Separators = separators
			}
			for i := range service.FooterHints {
				service.FooterHints[i].Key = replacer.Replace(service.FooterHints[i].Key)
				service.FooterHints[i].Label = replacer.Replace(service.FooterHints[i].Label)
			}
			if service.FooterHelpHint != nil {
				hint := *service.FooterHelpHint
				hint.Key = replacer.Replace(hint.Key)
				hint.Label = replacer.Replace(hint.Label)
				service.FooterHelpHint = &hint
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
		if !screen.LiteralBody || len(service.Content) == 0 {
			service.Content = screen.Body
		}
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

type activityTableColumns struct {
	time, source, message, state int
}

func activityRowTextWidth(width int) int {
	return max(20, width-8)
}

func activityTableColumnsFor(width int) activityTableColumns {
	cols := activityTableColumns{time: 8, source: 12, state: 8}
	if width < 40 {
		cols.time, cols.source, cols.state = 7, 8, 7
	}
	cols.message = max(8, width-cols.time-cols.source-cols.state-3)
	return cols
}

func operatorPadCell(text string, width int) string {
	text = ansi.Truncate(operatorText(text), width, "…")
	return text + strings.Repeat(" ", max(0, width-ansi.StringWidth(text)))
}

func operatorTableRelativeAgo(now time.Time, raw string) string {
	at, err := time.Parse(time.RFC3339Nano, raw)
	if err != nil {
		return operatorText(raw)
	}
	d := now.Sub(at)
	if d < 0 {
		d = 0
	}
	switch {
	case d >= 24*time.Hour:
		return fmt.Sprintf("%dd ago", int(d/(24*time.Hour)))
	case d >= time.Hour:
		return fmt.Sprintf("%dh ago", int(d/time.Hour))
	case d >= time.Minute:
		return fmt.Sprintf("%dm ago", int(d/time.Minute))
	default:
		return "now"
	}
}

func (m operatorModel) activityRow(now time.Time, rawTime, source, message, state string) string {
	cols := activityTableColumnsFor(activityRowTextWidth(m.width))
	return operatorPadCell(operatorTableRelativeAgo(now, rawTime), cols.time) + " " +
		operatorPadCell(source, cols.source) + " " +
		operatorPadCell(message, cols.message) + " " +
		operatorPadCell(state, cols.state)
}

func (m operatorModel) inboxRow(r api.OperatorInboxRow) string {
	state := r.Status
	if r.Visibility == "hidden" {
		state = "hidden"
	}
	return m.activityRow(m.observationTime(), r.CreatedAt, r.Source+"/"+r.ServiceID, r.Summary, state)
}

func (m operatorModel) queueRow(r api.OperatorQueueRow) string {
	source := r.ServiceID
	if r.Kind != "" {
		source += "/" + r.Kind
	}
	state := r.Status
	if state == "acknowledged" {
		state = "acked"
	}
	return m.activityRow(m.observationTime(), r.CreatedAt, source, r.Summary, state)
}

func (m operatorModel) auditRow(r api.OperatorAuditRow) string {
	message := r.Action
	if r.Summary != "" {
		if message != "" {
			message += " · "
		}
		message += r.Summary
	}
	return m.activityRow(m.observationTime(), r.Time, r.Actor, message, r.Status)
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
	case "inbox", "queue", "audit":
		cols := activityTableColumnsFor(activityRowTextWidth(m.width))
		return "  " + ui.Fit("TIME", cols.time) + " " + ui.Fit("SOURCE", cols.source) + " " + ui.Fit("MESSAGE", cols.message) + " " + ui.Fit("STATE", cols.state)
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
func (m operatorModel) persistentRailItems() []ui.RailItem {
	var items []ui.RailItem
	if m.service != "" && m.navigationLevel() >= 2 {
		items = m.serviceViewsRailItems()
	} else {
		items = m.l1RailItems()
	}
	for i := range items {
		items[i].Cursor = false
	}
	return items
}

func (m operatorModel) overlayFooterHints() []ui.FooterHint {
	hints := []ui.FooterHint{}
	seen := map[string]bool{}
	add := func(text string) {
		for _, group := range strings.Split(text, " · ") {
			group = strings.TrimSpace(group)
			if group == "" {
				continue
			}
			hint := ui.FooterHint{}
			if at := strings.Index(group, " "); at > 0 {
				hint = ui.FooterHint{Key: group[:at], Label: strings.TrimSpace(group[at+1:])}
			} else {
				hint = ui.FooterHint{Label: group}
			}
			if hint.Key == "" && hint.Label == "" {
				continue
			}
			key := hint.Key + "\x00" + hint.Label
			if seen[key] {
				continue
			}
			seen[key] = true
			hints = append(hints, hint)
		}
	}
	add(m.bindings().ForScope(m.keyScope()).Footer(m, false))
	add(m.operatorGlobalHints())
	return hints
}

func (m operatorModel) overlayHeaderParts() (string, string) {
	if m.service != "" && m.navigationLevel() >= 2 {
		sub := operatorText(m.service)
		if section := m.serviceFrameSubtitle(); section != "" {
			sub += " › " + section
		}
		return "Stack", sub
	}
	return m.l1RootLabel(), m.l1SubviewLabel()
}

func (m operatorModel) overlayBodyWidth() int {
	if m.width >= 40 && m.height >= 4 {
		return max(1, m.width-l1RailWidthFor(m.width)-3)
	}
	width := m.width
	if m.height >= 24 {
		width -= 2
	}
	return max(1, width)
}
func (m operatorModel) overlayContentHeight() int {
	if m.width >= 40 && m.height >= 4 {
		return max(1, m.height-4)
	}
	context, global := m.overlayFooterParts()
	height := m.height - 2 - len(context) - len(global)
	if m.height >= 24 {
		height -= 2
	}
	return max(1, height)
}
func (m operatorModel) overlayScreen(title string, content []string) string {
	width := max(1, m.width)
	if m.width >= 40 && m.height >= 4 {
		root, sub := m.overlayHeaderParts()
		frame := ui.ServiceScreen{
			Width:           width,
			Height:          m.height,
			Theme:           operatorUITheme(),
			Header:          m.l1Header(width, root, sub, m.l1LinkState()),
			TopLeft:         "Views",
			TopRight:        title,
			TopLeftFocused:  false,
			TopRightFocused: true,
			Rail:            m.persistentRailItems(),
			RailWidth:       l1RailWidthFor(width),
			RailPlain:       true,
			Content:         boundedScreenRows(append([]string(nil), content...), m.overlayBodyWidth()),
			FooterHints:     m.overlayFooterHints(),
			FooterInset:     1,
		}
		return m.renderScreen(ui.Screen{LiteralBody: true, Body: frame.Content, Service: &frame})
	}
	context, global := m.overlayFooterParts()
	budget := max(0, m.height-2-len(context)-len(global))
	body := boundedScreenRows(append([]string(nil), content...), m.overlayBodyWidth())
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
	case "queue":
		if index >= 0 && index < len(m.queue.Rows) {
			return m.queueRow(m.queue.Rows[index])
		}
	case "audit":
		if index >= 0 && index < len(m.audit.Rows) {
			return m.auditRow(m.audit.Rows[index])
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
