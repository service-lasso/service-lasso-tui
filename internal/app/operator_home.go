package app

import (
	"fmt"
	"strings"
	"time"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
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
	w := m.width
	now := m.observationTime()
	wide := w >= 100
	gutter := 2
	if w < 100 {
		gutter = 1
	}
	inner := w - 2*gutter
	if inner < 1 || m.height < 1 {
		return ""
	}
	current := m.pageSelectionCurrent() && m.services.Snapshot != ""
	runtime := m.stackRuntime
	runtimeStatus := m.stackRuntimeFreshness(now, runtime.receipt, runtime.status)
	var services []api.OperatorService
	if current {
		services = m.overviewServices()
	}
	running, stopped, unknown, healthy, unverified, attention := 0, 0, 0, 0, 0, 0
	attentionRows := []string{}
	failedChecks, httpPassed, httpFailed := 0, 0, 0
	for _, s := range services {
		switch s.Running {
		case "yes":
			running++
		case "no":
			stopped++
		default:
			unknown++
		}
		switch s.HealthStatus {
		case "healthy":
			healthy++
		case "unhealthy":
		default:
			unverified++
		}
		checks, checkStatus := m.stackCheckFor(s, now)
		httpCheckFailed := false
		if checkStatus == "" {
			httpCheckFailed = !checks.latest().Passed
			if httpCheckFailed {
				httpFailed++
			} else {
				httpPassed++
			}
		}
		if m.stackNeedsAttention(s, now) {
			attention++
			attentionRows = append(attentionRows, operatorText(s.ServiceID)+"  ·  "+m.stackIntentStatusText(s, now)+"  ·  observed summary")
		} else if httpCheckFailed {
			latest := checks.latest()
			at, _ := time.Parse(time.RFC3339Nano, latest.At)
			failedChecks++
			attention++
			attentionRows = append(attentionRows, fmt.Sprintf("%sZ  %s  ·  Latest HTTP check failed · %d ms", at.UTC().Format("15:04:05"), operatorText(s.ServiceID), latest.DurationMS))
		}
	}
	state := "Pending: no snapshot loaded for this selection."
	if current {
		state = "complete observation"
		if len(services) == 0 {
			state = "complete; no rows"
		}
		if !m.services.Complete {
			state = "incomplete observation; n next"
		}
		if m.services.Truncated {
			state = "truncated; omitted rows remain unknown"
		}
		if m.services.Stale || operatorSnapshotExpired(m.services.Expiry, now) {
			state = "stale; retained rows need refresh"
		}
	}
	if m.loading {
		state = "Loading… " + state
	}
	if m.errorText != "" {
		state = "Read failed · " + state
		attentionRows = append([]string{"Error: " + operatorText(m.errorText)}, attentionRows...)
		if m.discovery == nil {
			state = "Runtime API unavailable"
		}
	}
	age := m.overviewReadAge(now)
	if w < 80 {
		age = strings.ReplaceAll(age, "read age unavailable", "age unavailable")
		if current {
			state = "current"
			if !m.services.Complete {
				state = "partial · n next"
			}
			if m.services.Truncated {
				state = "truncated"
			}
			if m.services.Stale || operatorSnapshotExpired(m.services.Expiry, now) {
				state = "stale · refresh"
			}
		}
		if m.loading {
			state = "Loading · " + state
		}
		if m.errorText != "" {
			state = "Read failed · " + state
		}
	}
	lines := []string{m.operatorConnectionHeader(inner), m.navigationBreadcrumb()}
	lines = append(lines, m.rootTabRows(inner)...)
	lines = append(lines, operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" "+m.stackReadLabel(now)+" · "+state+m.stackFocusStatus(), inner)))

	if w < 80 || m.height < 24 {
		lines = []string{m.operatorConnectionHeader(inner), operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" "+age+" · "+state, inner)), padLine(m.navigationBreadcrumb()+" · "+m.navigationTabs(), inner)}
	}

	attentionCount := fmt.Sprintf("%d services", attention)
	if attention == 1 {
		attentionCount = "1 service"
	}
	values := []string{"Unavailable", "Unavailable", "Count unavailable", "Unavailable"}
	labels := []string{"HEALTH", "NEEDS ATTENTION", "ACTIVE OPERATIONS", "CORE UPTIME"}
	colors := []lipgloss.Color{operatorGreen, operatorCoral, operatorTeal, operatorTextColor}
	if !current {
		colors[0] = operatorMuted
	} else {
		checked := len(services) - unverified
		values[0] = fmt.Sprintf("%d healthy · %d/%d checked", healthy, checked, len(services))
		if checked == 0 {
			values[0] = fmt.Sprintf("0 of %d checked", len(services))
		}
		values[1] = fmt.Sprintf("%d need attention", attention)
		if !wide {
			values[0] = fmt.Sprintf("%d/%d checked", checked, len(services))
		}
		if !wide || failedChecks > 0 {
			values[1] = attentionCount
		}
		if checked == 0 {
			colors[0] = operatorMuted
		} else if healthy < checked {
			colors[0] = operatorAmber
		}
	}
	httpChecked := httpPassed + httpFailed
	if httpChecked != 0 {
		values[0] = fmt.Sprintf("%d of %d HTTP checked", httpChecked, len(services))
		if !wide {
			values[0] = fmt.Sprintf("%d/%d HTTP", httpChecked, len(services))
		}
		colors[0] = operatorGreen
		if httpFailed != 0 {
			colors[0] = operatorAmber
		}
	}
	if !wide {
		labels[1], labels[2] = "ATTENTION", "OPERATION"
		values[2] = "Unavailable"
	}
	if runtimeStatus != "" && runtimeStatus != "Unavailable" {
		values[2], values[3] = runtimeStatus, runtimeStatus
	}
	if runtimeStatus == "" {
		values[3] = stackUptime(runtime.frame.CoreUptimeMS, "")
		if operations := runtime.frame.ActiveOperations; operations != nil {
			values[2] = fmt.Sprintf("%d active · workspace", operations.Count)
			if !wide {
				labels[2] = "ACTIVE OPS"
				values[2] = fmt.Sprintf("%d workspace", operations.Count)
			}
		}
	}
	// Eight independent public signals. Narrow canvases use two tile rows.
	labels = []string{labels[0], "ATTENTION", "OPERATIONS", "LISTEN PORTS", "INBOX UNREAD", "BROKER", "TRAEFIK", "CORE UPTIME"}
	if w >= 120 && current {
		values[0] = fmt.Sprintf("%d/%d checked", len(services)-unverified, len(services))
		if httpChecked != 0 {
			values[0] = fmt.Sprintf("%d/%d HTTP", httpChecked, len(services))
		}
		values[1] = attentionCount
	}
	if values[2] == "Count unavailable" {
		values[2] = "Unavailable"
	}
	inboxTile := strings.ReplaceAll(m.fleetInboxLabel(), " visible unread", " vis unread")
	brokerTile := m.fleetBrokerLabel()
	if brokerTile == "read available" {
		brokerTile = "read OK"
	}
	values = []string{values[0], values[1], values[2], m.fleetAllocatedLabel(), inboxTile, brokerTile, m.fleetTraefikLabel(), values[3]}
	colors = append(colors[:3], operatorMuted, operatorTeal, operatorMuted, operatorMuted, operatorTextColor)
	details := []string{"listed", "listed", "workspace", "listen N/R", "+ = partial", "health N/R", m.fleetTraefikProcess(), "lane/log N/R"}
	if httpChecked != 0 {
		details[0] = fmt.Sprintf("%d pass · %d fail", httpPassed, httpFailed)
	}
	if w < 80 || m.height < 24 {
		labels = []string{labels[0], labels[1], labels[2], labels[7]}
		values = []string{values[0], values[1], values[2], values[7]}
		colors = []lipgloss.Color{colors[0], colors[1], colors[2], colors[7]}
		details = []string{details[0], details[1], details[2], details[7]}
	}
	if w < 120 && len(labels) == 8 {
		labels[3] = "LISTEN PORTS N/R"
	}
	columns := 8
	if w < 120 || len(labels) == 4 {
		columns = 4
	}
	tileHeight := 3
	if m.height < 30 {
		tileHeight = 2
	}
	for start := 0; start < len(labels); start += columns {
		for line := 0; line < tileHeight; line++ {
			row := ""
			for col := 0; col < columns; col++ {
				i := start + col
				tw := (inner - columns + 1) / columns
				if col == columns-1 {
					tw = inner - columns + 1 - (columns-1)*tw
				}
				if columns == 8 {
					if col == 3 {
						tw += 2
					}
					if col == 7 {
						tw -= 2
					}
				}
				text := labels[i]
				style := operatorBaseStyle.Foreground(operatorMuted).Bold(true)
				if line == 1 {
					text = values[i]
					style = style.Foreground(colors[i])
				}
				if line == 2 {
					text = details[i]
				}
				if col > 0 {
					row += operatorRender(operatorCanvasStyle, " ")
				}
				rail := operatorBaseStyle.Foreground(colors[i]).Background(colors[i])
				row += operatorRender(rail, "▌") + operatorRender(style, padLine(text, tw-1))
			}
			lines = append(lines, row)
		}
	}

	if w >= 120 && m.height >= 30 {
		lines = append(lines, operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" Ports · "+m.fleetPortDetail()+" · Proxy ready / Broker locks / REC / URLs: not reported by Core", inner)))
	}
	incidentRows, provenance := m.stackIncidentRows(now, runtimeStatus, services)
	if len(incidentRows) != 0 {
		attentionRows = incidentRows
	}
	if runtimeStatus == "Unavailable" && failedChecks > 0 {
		provenance = "Incident history unavailable · observed HTTP checks and service summaries"
	}
	// Reserve a separate attention panel, footer and gaps before sizing the list.
	feedLimit := 6
	if wide && m.height >= 30 {
		feedLimit = 8
	}
	feedHeight := min(feedLimit, max(4, len(attentionRows)+2))
	if m.height < 24 || !wide {
		feedHeight = 2
	}
	footers := m.footerLines(inner)
	dockHeight := 0
	if m.stackLogsDock && !m.stackZoom {
		dockHeight = 3
	}
	gap := 1
	if !wide || m.height < 24 {
		gap = 0
	}
	bodyHeight := m.height - len(lines) - feedHeight - gap - len(footers) - dockHeight
	if dockHeight != 0 && wide && bodyHeight >= 5 {
		dockHeight = 5
		bodyHeight -= 2
	}
	// At the reference height, use spare rows inside the data panels. Keep
	// the attention feed near the data on tall, sparse canvases.
	if wide && m.height > 36 {
		bodyHeight = min(bodyHeight, max(10, len(services)+3))
	}
	if bodyHeight < 3 {
		bodyHeight = 3
	}
	leftWidth := (inner - 2) * 58 / 100
	rightWidth := inner - leftWidth - 2
	listHeight, inspectorHeight := bodyHeight, bodyHeight
	stripWidth := 0
	if wide {
		stripWidth = 7
	} else if w >= 80 {
		stripWidth = 4
	}
	if !wide {
		leftWidth, rightWidth = inner, inner
		inspectorHeight = 3
		if m.stackLogsDock && !m.stackZoom {
			inspectorHeight = 2
		}
		listHeight = max(3, bodyHeight-inspectorHeight)
	}
	if m.stackZoom {
		listHeight, inspectorHeight = bodyHeight, bodyHeight
	}
	if m.stackZoom {
		leftWidth, rightWidth = inner, inner
	}
	uptimeWidth := 10
	latencyWidth := 0
	if w >= 140 {
		latencyWidth = 5
		stripWidth = 5
	}
	stateWidth := 0
	nameWidth := max(8, (leftWidth-5)*60/100)
	if stripWidth > 0 {
		stateWidth = 19
		if wide && w < 120 {
			stateWidth = 12
			stripWidth = 2
		}
		nameWidth = leftWidth - 15 - stateWidth - uptimeWidth - stripWidth - latencyWidth
		if latencyWidth > 0 {
			nameWidth--
		}
	}
	// Reserve the service rows here. Render only the visible rows once the
	// viewport and selection offset are known.
	listRows := make([]string, len(services))
	selected := m.row
	title := "SERVICES · " + m.stackFavorites(services, current)
	if m.focus == 0 {
		title = "VIEWS · Enter opens"
		listRows = m.displayRows()
		for i := range listRows {
			mark := "  "
			if i == m.row {
				mark = "> "
			}
			listRows[i] = mark + operatorText(listRows[i])
		}
	}
	if len(listRows) == 0 {
		if current {
			listRows = []string{"No services in this observation."}
		} else {
			listRows = []string{"Waiting for a current observation."}
		}
	}
	// Keep column labels fixed while the selected observation scrolls.
	columnHeader := m.focus == 1 && listHeight >= 5
	visible := listHeight - 2
	if columnHeader {
		visible--
	}
	start := operatorVisibleStart(selected, len(listRows), visible)
	paneHeight := listHeight
	if columnHeader {
		paneHeight--
	}
	list := operatorPane(title, listRows[start:], leftWidth, paneHeight, selected-start, operatorMuted)
	if m.focus == 1 {
		if wide {
			name, order := " SERVICES", "Runtime order "
			if favorites := m.stackFavorites(services, current); strings.Contains(favorites, "listed:") {
				order = ansi.Truncate(favorites, max(1, leftWidth-ansi.StringWidth(name)-1), "…") + " "
			}
			list[0] = operatorRender(operatorBandStyle.Bold(true), padLine(name, leftWidth-ansi.StringWidth(order))) +
				operatorRender(operatorBandStyle.Foreground(operatorMuted), order)
		}
		for j := 0; j < visible && start+j < len(services); j++ {
			i := start + j
			s := services[i]
			style := operatorBaseStyle
			if i%2 == 1 {
				style = style.Background(operatorStripe)
			}
			rail, marker := operatorRender(style, " "), "  "
			if i == m.row {
				style = operatorFocusStyle.Foreground(operatorTextColor)
				rail, marker = operatorRender(operatorFocusStyle, "▌"), "> "
			}
			name := operatorText(s.ServiceID)
			if m.favoriteLabel(s.ServiceID, s.Generation) == "true" {
				star := "★ "
				if operatorASCII {
					star = "* "
				}
				name = star + name
			}
			prefix := marker + padLine(name, nameWidth) + "  "
			statusWidth := leftWidth - 1 - ansi.StringWidth(prefix)
			if stripWidth > 0 {
				statusWidth = stateWidth
			}
			checks, status := m.stackCheckFor(s, now)
			serviceStatus, serviceColor := m.stackIntentStatus(s, checks, status, now)
			glyph := ""
			if s.Running == "yes" {
				glyph = "● "
			}
			if s.Running == "no" {
				glyph = "■ "
			}
			if operatorASCII {
				glyph = strings.NewReplacer("●", "*", "■", "#").Replace(glyph)
			}
			statusText := serviceStatus
			if glyph == "" {
				statusText += " ?"
			}
			tail := operatorRender(style.Foreground(serviceColor), glyph+padLine(statusText, max(1, statusWidth-ansi.StringWidth(glyph))))
			if stripWidth > 0 {
				runtime, runtimeStatus := m.stackServiceRuntimeFor(s, now)
				uptime := ""
				if s.Running == "yes" {
					uptime = stackRunUptime(s, runtime, runtimeStatus)
				}
				switch uptime {
				case "Unavailable":
					uptime = "N/A"
				case "Access denied":
					uptime = "Denied"
				case "Read failed":
					uptime = "Read error"
				}
				tail += operatorRender(style.Foreground(operatorMuted), " "+padLine(uptime, uptimeWidth)+" "+padLine(stackUpdateLabel(s), 3)+" "+padLine("N/R", 3)+" ") +
					stackCheckStrip(checks, status, style, stripWidth)
				if latencyWidth > 0 {
					tail += operatorRender(style.Foreground(operatorMuted), " "+stackLatencyMini(checks, status, latencyWidth))
				}
			}
			list[1+j] = rail + operatorRender(style, prefix) + tail
		}
	}
	if columnHeader {
		header := "   " + padLine("NAME", nameWidth) + "  STATE"
		if stripWidth > 0 {
			header = "   " + padLine("NAME", nameWidth) + "  " + padLine("STATE", stateWidth) + " " + padLine("RUN UPTIME", uptimeWidth) + " UPD REC 15M CHECKS"
			if latencyWidth > 0 {
				header = padLine(header, leftWidth-latencyWidth-1) + " LAT"
			}
		}
		list = append(list[:1], append([]string{operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(header, leftWidth))}, list[1:]...)...)
	}
	footer := fmt.Sprintf(" running %d · stopped %d · unknown %d", running, stopped, unknown)
	if stripWidth > 0 && m.focus == 1 {
		footer = padLine(footer, leftWidth-30) + "15M CHECKS · █ pass ▂ fail · gap"
	}
	list[len(list)-1] = operatorRender(operatorBandStyle.Foreground(operatorMuted), padLine(footer, leftWidth))
	inspector := []string{"No selected service observation."}
	inspectorTitle := "INSPECTOR"
	if m.focus == 0 {
		inspector = []string{"Focus: Views", "↑↓ select a declared view", "Enter opens · Tab returns to services", "Unavailable views retain API admission."}
	}
	detail := operatorPane(inspectorTitle, inspector, rightWidth, inspectorHeight, -1, operatorTeal)
	if m.focus == 1 && m.row >= 0 && m.row < len(services) {
		s := services[m.row]
		inspectorTitle = operatorText(s.DisplayName)
		if m.stackPane == 1 {
			inspectorTitle = "▶ " + inspectorTitle
		}
		checks, state := m.stackCheckFor(s, now)
		inspectorStatus, inspectorColor := m.stackIntentStatus(s, checks, state, now)
		inspectorStatus = strings.ToUpper(inspectorStatus)
		band := operatorFocusStyle
		nameWidth := rightWidth - ansi.StringWidth(inspectorStatus) - 2
		detail[0] = operatorRender(band, padLine(" "+inspectorTitle, nameWidth)) +
			operatorRender(band.Foreground(inspectorColor), " "+inspectorStatus+" ")
		runtime, runtimeStatus := m.stackServiceRuntimeFor(s, now)
		metrics := "Uptime " + stackRunUptime(s, runtime, runtimeStatus) + " · Restarts " + stackRestartCount(runtime, runtimeStatus)
		content := stackCheckLatencyRows(checks, state, s, metrics, rightWidth, inspectorHeight-1, m.overviewPaused)
		for i := 1; i < len(detail); i++ {
			detail[i] = operatorRender(operatorBaseStyle, strings.Repeat(" ", rightWidth))
		}
		copy(detail[1:], content)
	}
	if m.stackZoom {
		pane := list
		if m.stackPane == 1 {
			pane = detail
		}
		if m.stackPane == 2 {
			pane = m.stackDockRows(inner, bodyHeight)
		}
		lines = append(lines, pane...)
	} else if wide {
		for i := range list {
			lines = append(lines, list[i]+"  "+detail[i])
		}
	} else {
		lines = append(lines, list...)
		lines = append(lines, detail...)
	}
	if m.stackLogsDock && !m.stackZoom {
		lines = append(lines, m.stackDockRows(inner, dockHeight)...)
	}
	if gap > 0 {
		lines = append(lines, "")
	}
	if len(attentionRows) == 0 {
		observations := "No conditions requiring attention observed."
		if !current {
			observations = "Observed service conditions unavailable."
		}
		attentionRows = append(attentionRows, observations)
	}
	attentionRows = append(attentionRows, provenance)
	// Keep the incident provenance visible even when many services need attention.
	if len(attentionRows) > feedHeight-1 {
		if feedHeight == 2 && m.errorText != "" {
			attentionRows = []string{"Error: " + operatorText(m.errorText)}
		} else if feedHeight == 2 && len(incidentRows) > 0 {
			attentionRows = []string{attentionRows[0] + " · " + provenance}
		} else {
			attentionRows = append(attentionRows[:feedHeight-2], attentionRows[len(attentionRows)-1])
		}
	}
	feed := operatorPane("NEEDS ATTENTION", attentionRows, inner, feedHeight, -1, operatorCoral)
	alert := operatorBandStyle.Background(operatorAlertBand).Foreground(operatorCoral)
	heading := " NEEDS ATTENTION · " + attentionCount
	if w < 80 && len(incidentRows) > 0 {
		heading = " Core incidents · UTC · listed services"
	}
	count := fmt.Sprintf(" · unverified %d", unverified)
	if wide {
		count = fmt.Sprintf("unverified %d ", unverified)
		heading = padLine(heading, inner-1-len(count))
	}
	feed[0] = operatorRender(alert, "▌") + operatorRender(alert.Bold(true), heading) +
		operatorRender(alert, padLine(count, inner-1-ansi.StringWidth(heading)))
	lines = append(lines, feed...)
	// Tiny canvases can hit panel minimum heights. Spend blank spacing before
	// sacrificing any observation or complete footer group.
	for i := len(lines) - 1; len(lines)+len(footers) > m.height && i >= 0; i-- {
		if strings.TrimSpace(ansi.Strip(lines[i])) == "" {
			lines = append(lines[:i], lines[i+1:]...)
		}
	}
	if len(lines)+len(footers) > m.height {
		lines = lines[:max(0, m.height-len(footers))]
	}
	// Keep recovery commands at the physical bottom without separating data
	// from its attention feed on a tall terminal.
	for len(lines) < m.height-len(footers) {
		lines = append(lines, "")
	}
	for _, footer := range footers {
		lines = append(lines, padLine(footer, inner))
	}
	if len(lines) > m.height {
		lines = lines[:m.height]
	}
	// Apply outer canvas gutters only after all cell-bounded surfaces are composed.
	for i, line := range lines {
		lines[i] = operatorRender(operatorCanvasStyle, strings.Repeat(" ", gutter)) + line + operatorRender(operatorCanvasStyle, strings.Repeat(" ", max(gutter, inner+gutter-ansi.StringWidth(line))))
	}
	if w >= 80 && m.height >= 24 {
		return m.composeReadScreen(lines, len(m.rootTabRows(inner)), len(footers))
	}
	return m.renderScreen(ui.Screen{Body: lines})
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
		line += operatorRender(operatorCanvasStyle.Foreground(operatorMuted), "   Tab / ←→ All views")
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
