package app

import (
	"fmt"
	"net/url"
	"sort"
	"strings"
	"time"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type stackLinkState uint8

const (
	stackLinkLive stackLinkState = iota
	stackLinkConnecting
	stackLinkOffline
)

type stackScreenRow struct {
	service         api.OperatorService
	index           int
	state           string
	glyph           string
	stateColor      lipgloss.Color
	uptime          string
	uptimeDuration  time.Duration
	uptimeKnown     bool
	port            string
	ports           []string
	description     string
	version         string
	restarts        string
	health          string
	healthColor     lipgloss.Color
	check           string
	checkPassed     bool
	checkKnown      bool
	failing         bool
	attentionReason string
	checks          stackServiceChecks
	checksStatus    string
	started         time.Time
	startedKnown    bool
	runtime         api.OperatorStackServiceRuntime
	runtimeStatus   string
	approval        string
	approvalColor   lipgloss.Color
}

type stackScreenEvent struct {
	at      time.Time
	service string
	message string
	danger  bool
}

func (m operatorModel) stackCoreEndpoint() string {
	if metadata, ok := m.connections.(interface{ CurrentProfile() api.ConnectionProfile }); ok {
		if parsed, err := url.Parse(metadata.CurrentProfile().URL); err == nil && parsed.Host != "" {
			return operatorText(parsed.Host)
		}
	}
	if value := m.connection; value != "" {
		if at := strings.LastIndex(value, "@"); at >= 0 && at+1 < len(value) {
			return operatorText(value[at+1:])
		}
	}
	return ""
}

func (m operatorModel) stackLink() stackLinkState {
	if m.errorText != "" {
		return stackLinkOffline
	}
	if m.discovery == nil || !m.pageSelectionCurrent() || m.services.Snapshot == "" || m.pageSelectionExpired(m.observationTime()) {
		return stackLinkConnecting
	}
	return stackLinkLive
}

func (m operatorModel) stackInboxCount() (string, bool) {
	label := m.fleetInboxLabel()
	fields := strings.Fields(label)
	if len(fields) == 0 || !strings.HasSuffix(label, "visible unread") {
		return "", false
	}
	value := fields[0]
	ok := value != "?"
	for _, r := range value {
		if (r < '0' || r > '9') && r != '+' {
			ok = false
			break
		}
	}
	if !ok {
		return "", false
	}
	digits := strings.TrimSuffix(value, "+")
	if digits == "" {
		return "", false
	}
	n := 0
	for _, r := range digits {
		if r < '0' || r > '9' {
			return "", false
		}
		n = n*10 + int(r-'0')
	}
	if n <= 0 {
		return "", false
	}
	return value, true
}

type headerSpan struct {
	text  string
	style lipgloss.Style
}

func renderHeaderSpans(spans []headerSpan) string {
	var b strings.Builder
	for _, span := range spans {
		if span.text == "" {
			continue
		}
		b.WriteString(operatorRender(span.style, span.text))
	}
	return b.String()
}

func planeWidth(spans []headerSpan) int {
	total := 0
	for _, span := range spans {
		total += ansi.StringWidth(span.text)
	}
	return total
}

func (m operatorModel) stackScreenHeader(width int) string {
	subview := "Services"
	if m.journey == "graph" {
		subview = "Graph"
	}
	return m.l1Header(width, "Stack", subview, m.stackLink())
}

func (m operatorModel) stackRailItems() []ui.RailItem {
	return m.l1RailItems()
}

func operatorCompactDuration(d time.Duration) string {
	if d < 0 {
		d = 0
	}
	seconds := int64(d / time.Second)
	days := seconds / 86400
	hours := seconds % 86400 / 3600
	minutes := seconds % 3600 / 60
	secs := seconds % 60
	switch {
	case days > 0:
		if hours == 0 {
			return fmt.Sprintf("%dd", days)
		}
		return fmt.Sprintf("%dd %dh", days, hours)
	case hours > 0:
		if minutes == 0 {
			return fmt.Sprintf("%dh", hours)
		}
		return fmt.Sprintf("%dh %dm", hours, minutes)
	case minutes > 0:
		if secs == 0 {
			return fmt.Sprintf("%dm", minutes)
		}
		return fmt.Sprintf("%dm %ds", minutes, secs)
	default:
		return fmt.Sprintf("%ds", seconds)
	}
}

func operatorRelativeAgo(now, at time.Time) string {
	if at.IsZero() {
		return ""
	}
	d := now.Sub(at)
	if d < 0 {
		d = 0
	}
	if d < time.Minute {
		seconds := int(d / time.Second)
		if seconds < 1 {
			return "now"
		}
		return fmt.Sprintf("%ds ago", seconds)
	}
	seconds := int64(d / time.Second)
	days := seconds / 86400
	hours := seconds % 86400 / 3600
	minutes := seconds % 3600 / 60
	switch {
	case days > 0:
		if hours == 0 {
			return fmt.Sprintf("%dd ago", days)
		}
		return fmt.Sprintf("%dd %dh ago", days, hours)
	case hours > 0:
		if minutes == 0 {
			return fmt.Sprintf("%dh ago", hours)
		}
		return fmt.Sprintf("%dh %dm ago", hours, minutes)
	default:
		return fmt.Sprintf("%dm ago", minutes)
	}
}

func stackRuntimeDuration(ms *int64) (time.Duration, bool) {
	if ms == nil || *ms < 0 {
		return 0, false
	}
	return time.Duration(*ms) * time.Millisecond, true
}

func (m operatorModel) stackPorts() map[string][]string {
	now := m.observationTime()
	s := m.fleetSignals
	if !m.fleetSignalCurrent(s) || s.networkErr != nil || s.network.SnapshotID == "" || operatorSnapshotExpired(s.network.ExpiresAt, now) {
		return nil
	}
	sets := map[string]map[int]bool{}
	for _, row := range s.network.Rows {
		if row.ServiceID == "" || !row.Allocated || row.Port == nil {
			continue
		}
		if sets[row.ServiceID] == nil {
			sets[row.ServiceID] = map[int]bool{}
		}
		sets[row.ServiceID][*row.Port] = true
	}
	out := map[string][]string{}
	for id, ports := range sets {
		values := make([]int, 0, len(ports))
		for port := range ports {
			values = append(values, port)
		}
		sort.Ints(values)
		labels := make([]string, len(values))
		for i, port := range values {
			labels[i] = fmt.Sprint(port)
		}
		out[id] = labels
	}
	return out
}

func stackStateFor(m operatorModel, service api.OperatorService, checks stackServiceChecks, checkStatus string, now time.Time) (string, string, lipgloss.Color, bool, string) {
	if service.HealthStatus == "unhealthy" {
		return "failing", "✕", operatorCoral, true, "unhealthy"
	}
	if checkStatus == "" && !checks.latest().Passed {
		return "failing", "✕", operatorCoral, true, "HTTP check failed"
	}
	if service.Running == "no" {
		if intent, _ := m.stackIntent(service, now); intent == "expected" {
			return "failing", "✕", operatorCoral, true, "stopped unexpectedly"
		}
		return "stopped", "■", operatorMuted, false, ""
	}
	if service.Running == "yes" {
		return "running", "●", operatorGreen, false, ""
	}
	return "", "", operatorMuted, false, ""
}

func (m operatorModel) stackServiceVersion(service api.OperatorService) string {
	for _, row := range m.installed.Rows {
		if row.ServiceID != service.ServiceID {
			continue
		}
		if row.InstalledVersion != nil && strings.TrimSpace(operatorText(*row.InstalledVersion)) != "" {
			return strings.TrimSpace(operatorText(*row.InstalledVersion))
		}
		if row.DeclaredVersion != nil && strings.TrimSpace(operatorText(*row.DeclaredVersion)) != "" {
			return strings.TrimSpace(operatorText(*row.DeclaredVersion))
		}
	}
	for _, row := range m.catalog.Rows {
		if row.ServiceID != nil && *row.ServiceID == service.ServiceID && row.InstalledVersion != nil && strings.TrimSpace(operatorText(*row.InstalledVersion)) != "" {
			return strings.TrimSpace(operatorText(*row.InstalledVersion))
		}
	}
	return ""
}

func stackPortCell(values []string) string {
	if len(values) == 0 {
		return ""
	}
	if len(values) == 1 {
		return values[0]
	}
	return fmt.Sprintf("%s +%d", values[0], len(values)-1)
}

func (m operatorModel) stackScreenRows(now time.Time) ([]stackScreenRow, time.Time) {
	services := m.overviewServices()
	ports := m.stackPorts()
	observed := now
	if parsed, err := time.Parse(time.RFC3339Nano, m.stackRuntime.frame.ObservedAt); err == nil {
		observed = parsed
	} else if !m.stackRuntime.receipt.IsZero() {
		observed = m.stackRuntime.receipt
	}
	incidentFailures := map[string]string{}
	if m.stackRuntime.frame.Incidents != nil && m.stackRuntime.status == "" {
		latest := map[string]time.Time{}
		for _, incident := range *m.stackRuntime.frame.Incidents {
			message, danger := stackIncidentMessage(incident.Kind)
			if !danger || message == "" {
				continue
			}
			at, err := time.Parse(time.RFC3339Nano, incident.At)
			if err != nil {
				continue
			}
			if previous, ok := latest[incident.ServiceID]; !ok || at.After(previous) {
				latest[incident.ServiceID] = at
				incidentFailures[incident.ServiceID] = message
			}
		}
	}
	rows := make([]stackScreenRow, 0, len(services))
	for i, service := range services {
		checks, checkStatus := m.stackCheckFor(service, now)
		state, glyph, color, failing, reason := stackStateFor(m, service, checks, checkStatus, now)
		if message, ok := incidentFailures[service.ServiceID]; ok && !failing {
			state, glyph, color, failing, reason = "failing", "✕", operatorCoral, true, message
		}
		runtime, runtimeStatus := m.stackServiceRuntimeFor(service, now)
		row := stackScreenRow{
			service: service, index: i, state: state, glyph: glyph, stateColor: color,
			checks: checks, checksStatus: checkStatus, failing: failing, attentionReason: reason,
			runtime: runtime, runtimeStatus: runtimeStatus,
		}
		if duration, ok := stackRuntimeDuration(runtime.UptimeMS); ok && service.Running == "yes" && runtimeStatus == "" {
			row.uptimeKnown = true
			row.uptimeDuration = duration
			row.uptime = operatorCompactDuration(duration)
			row.started = observed.Add(-duration)
			row.startedKnown = true
		}
		if service.HealthStatus == "healthy" {
			row.health = "healthy"
			row.healthColor = operatorGreen
		} else if service.HealthStatus == "unhealthy" {
			row.health = "unhealthy"
			row.healthColor = operatorCoral
		}
		if runtimeStatus == "" && runtime.RestartCount != nil {
			row.restarts = fmt.Sprint(*runtime.RestartCount)
		}
		if values := ports[service.ServiceID]; len(values) > 0 {
			row.ports = append([]string(nil), values...)
			row.port = stackPortCell(values)
		}
		row.description = strings.TrimSpace(operatorText(service.Description))
		row.version = m.stackServiceVersion(service)
		if label, tone, ok := m.serviceApprovalDisplay(service.ServiceID); ok {
			row.approval = label
			row.approvalColor = approvalToneColor(tone)
		}
		if checkStatus == "" {
			row.checkKnown = true
			row.checkPassed = checks.latest().Passed
			if row.checkPassed {
				row.check = "pass"
			} else {
				row.check = "fail"
			}
		}
		rows = append(rows, row)
	}
	return rows, observed
}

func stackIncidentMessage(kind string) (string, bool) {
	switch kind {
	case "http_check_failed":
		return "HTTP check failed", true
	case "health_failed":
		return "health check failed", true
	case "service_stopped":
		return "stopped", true
	case "operation_failed":
		return "operation failed", true
	case "operation_active":
		return "operation in progress", false
	}
	return "", false
}

func (m operatorModel) stackEvents(rows []stackScreenRow, observed time.Time) []stackScreenEvent {
	events := []stackScreenEvent{}
	restarts := map[string]int64{}
	for _, row := range rows {
		if row.runtimeStatus == "" && row.runtime.RestartCount != nil {
			restarts[row.service.ServiceID] = *row.runtime.RestartCount
		}
		if row.startedKnown {
			events = append(events, stackScreenEvent{at: row.started, service: row.service.ServiceID, message: "started"})
		}
	}
	frame := m.stackRuntime.frame
	if frame.Incidents != nil && m.stackRuntime.status == "" {
		valid := map[string]bool{}
		for _, row := range rows {
			valid[row.service.ServiceID] = true
		}
		for _, incident := range *frame.Incidents {
			if !valid[incident.ServiceID] {
				continue
			}
			at, err := time.Parse(time.RFC3339Nano, incident.At)
			if err != nil {
				continue
			}
			message, danger := stackIncidentMessage(incident.Kind)
			if message == "" {
				continue
			}
			if count := restarts[incident.ServiceID]; count > 0 {
				message += fmt.Sprintf(" · restarted %d×", count)
			}
			events = append(events, stackScreenEvent{at: at, service: incident.ServiceID, message: message, danger: danger})
		}
	}
	sort.SliceStable(events, func(i, j int) bool { return events[i].at.After(events[j].at) })
	return events
}

func (m operatorModel) stackAttention(rows []stackScreenRow, events []stackScreenEvent, now time.Time) int {
	count := 0
	for _, row := range rows {
		if row.failing {
			count++
		}
	}
	return count
}

func (m operatorModel) stackConnectingRows(width, height int, link stackLinkState) []string {
	if height <= 0 {
		return nil
	}
	return m.l1CenteredRows(width, height, m.l1ConnectingLines(link, width, nil))
}

type stackTableColumns struct {
	inset                     int
	name, state, uptime, port int
	health, check, approval   int
}

func stackTableColumnsFor(width int, showHealth, showCheck, showApproval bool) stackTableColumns {
	cols := stackTableColumns{}
	switch {
	case width >= 110:
		cols.inset = 2
		cols.name, cols.state, cols.uptime = 21, 18, 13
	case width >= 90:
		cols.inset = 2
		cols.name, cols.state, cols.uptime = 21, 18, 13
	case width >= 56:
		cols.inset = 1
		cols.name, cols.state, cols.uptime = 16, 13, 9
	case width >= 34:
		cols.inset = 1
		cols.name, cols.state, cols.uptime = 12, 10, 7
	default:
		cols.inset = 1
		cols.name = max(4, width-cols.inset-12)
		cols.state, cols.uptime = 8, 4
	}
	remaining := width - cols.inset - cols.name - cols.state - cols.uptime
	if showHealth {
		cols.health = 9
		remaining -= cols.health
	}
	if showCheck {
		cols.check = 7
		remaining -= cols.check
	}
	if showApproval {
		cols.approval = 17
		if cols.approval > remaining-1 {
			cols.approval = max(8, remaining-1)
		}
		remaining -= cols.approval
	}
	cols.port = max(1, remaining)
	return cols
}

func stackPad(style lipgloss.Style, text string, width int) string {
	if width <= 0 {
		return ""
	}
	text = ansi.Truncate(text, width, "…")
	return operatorRender(style, text) + operatorRender(style, strings.Repeat(" ", max(0, width-ansi.StringWidth(text))))
}

func stackTableRowLine(style lipgloss.Style, name, approval, state, uptime, port, health, check string, approvalColor, stateColor lipgloss.Color, cols stackTableColumns, nameBold bool) string {
	nameStyle := style
	if nameBold {
		nameStyle = style.Bold(true)
	}
	line := operatorRender(style, strings.Repeat(" ", cols.inset))
	line += stackPad(nameStyle, name, cols.name)
	if cols.approval > 0 {
		line += stackPad(style.Foreground(approvalColor), approval, cols.approval)
	}
	if cols.health > 0 {
		line += stackPad(style.Foreground(operatorMuted), health, cols.health)
	}
	line += stackPad(style.Foreground(stateColor), state, cols.state)
	if cols.check > 0 {
		line += stackPad(style.Foreground(operatorMuted), check, cols.check)
	}
	line += stackPad(style, uptime, cols.uptime)
	if cols.port > 1 {
		line += stackPad(style, port, cols.port-1) + operatorRender(style, " ")
	} else {
		line += stackPad(style, port, cols.port)
	}
	return line
}

func stackHelpHint() *ui.FooterHint { return &ui.FooterHint{Key: "?", Label: "help"} }

func (m operatorModel) stackFooterHints(link stackLinkState, selected *stackScreenRow, canOpen bool) ([]ui.FooterHint, *ui.FooterHint) {
	if m.railFocused && m.navigationLevel() == 1 {
		return m.l1FooterHints(link)
	}
	if link != stackLinkLive {
		return []ui.FooterHint{
			{Key: "F5", Label: "retry"},
			{Key: ",", Label: "settings"},
			{Key: ":", Label: "palette"},
			{Key: "q", Label: "quit"},
		}, stackHelpHint()
	}
	if m.stackWorkspaceAvailable() && (m.stackPane == 1 || m.stackPane == 2) {
		return []ui.FooterHint{
			{Key: "↑/↓", Label: "scroll"},
			{Key: "Tab", Label: "panels"},
			{Key: ":", Label: "palette"},
		}, stackHelpHint()
	}
	hints := []ui.FooterHint{}
	if canOpen {
		hints = append(hints, ui.FooterHint{Key: "Enter", Label: "open"})
	}
	if selected != nil {
		if selected.state == "running" {
			hints = append(hints, ui.FooterHint{Key: "X", Label: "stop"})
		} else if selected.state == "stopped" || selected.state == "failing" {
			hints = append(hints, ui.FooterHint{Key: "S", Label: "start"})
		}
		if selected.state == "running" || selected.state == "stopped" || selected.state == "failing" {
			hints = append(hints, ui.FooterHint{Key: "R", Label: "restart"})
		}
		if label, _, ok := m.serviceApprovalDisplay(selected.service.ServiceID); ok && label == "Awaiting Approval" && m.approveShortcutAvailable() {
			hints = append(hints, ui.FooterHint{Key: "A", Label: "approve"})
		}
	}
	if m.stackWorkspaceAvailable() && !m.railFocused {
		hints = append(hints, ui.FooterHint{Key: "Tab", Label: "panels"})
	}
	hints = append(hints, ui.FooterHint{Key: ":", Label: "palette"})
	return hints, stackHelpHint()
}

func (m operatorModel) stackAttentionLine(rows []stackScreenRow, events []stackScreenEvent, now time.Time, width int) string {
	attentionCount := m.stackAttention(rows, events, now)
	if attentionCount == 0 {
		return ""
	}
	var selected *stackScreenRow
	for i := range rows {
		if rows[i].failing {
			selected = &rows[i]
			break
		}
	}
	if selected == nil {
		return ""
	}
	countLabel := fmt.Sprintf("%d needs attention", attentionCount)
	if attentionCount == 1 {
		countLabel = "1 needs attention"
	}
	reason := selected.attentionReason
	var latest *stackScreenEvent
	for i := range events {
		if events[i].service == selected.service.ServiceID && (latest == nil || events[i].at.After(latest.at)) {
			event := events[i]
			if event.message != "started" {
				latest = &event
			}
		}
	}
	if latest != nil {
		reason = strings.Split(latest.message, " · ")[0]
	}
	facts := []string{operatorText(selected.service.ServiceID) + " " + reason}
	if selected.restarts != "" && selected.restarts != "0" {
		facts = append(facts, "restarted "+selected.restarts+"×")
	}
	when := time.Time{}
	if latest != nil {
		when = latest.at
	} else if selected.startedKnown {
		when = selected.started
	}
	if ago := operatorRelativeAgo(now, when); ago != "" && ago != "now" {
		facts = append(facts, ago)
	}
	plain := " ▲ " + countLabel
	if len(facts) > 0 {
		plain += " · " + strings.Join(facts, " · ")
	}
	plain = ansi.Truncate(plain, width, "…")
	prefix := " ▲ " + countLabel
	if ansi.StringWidth(prefix) > width {
		prefix = ansi.Truncate(prefix, width, "…")
		line := operatorCanvasStyle.Bold(true).Foreground(operatorCoral)
		return operatorRender(line, " "+prefix) + operatorRender(operatorCanvasStyle, strings.Repeat(" ", max(0, width-1-ansi.StringWidth(prefix))))
	}
	rest := strings.TrimPrefix(plain, prefix)
	body := operatorRender(operatorCanvasStyle.Background(operatorCanvas).Bold(true).Foreground(operatorCoral), prefix) +
		operatorRender(operatorCanvasStyle.Background(operatorCanvas).Foreground(operatorCoral), rest)
	used := ansi.StringWidth(prefix) + ansi.StringWidth(rest)
	if used < width {
		body += operatorRender(operatorCanvasStyle, strings.Repeat(" ", width-used))
	}
	return body
}

func (m operatorModel) stackScreenView() string {
	w, h := max(1, m.width), max(1, m.height)
	now := m.observationTime()
	link := m.stackLink()
	_, contentWidth, innerHeight := m.l1Dimensions(w, h)
	extraNotices := append([]string{}, m.l1NoticeLines(contentWidth)...)
	extraNotices = append(extraNotices, m.l1OperationLines(contentWidth)...)
	if len(extraNotices) > 0 {
		innerHeight = max(0, innerHeight-len(extraNotices))
	}

	var events []stackScreenEvent
	var selected *stackScreenRow
	var content []string
	seps := map[int]ui.ServiceSeparator{}
	inspectorRows := []stackInspectorKV{}
	attLine := ""

	centered := link != stackLinkLive
	if centered {
		content = m.stackConnectingRows(contentWidth, innerHeight, link)
	} else {
		rows, observed := m.stackScreenRows(now)
		events = m.stackEvents(rows, observed)
		if m.row >= 0 && m.row < len(rows) {
			selected = &rows[m.row]
		}
		if selected == nil && len(rows) > 0 {
			selected = &rows[0]
		}
		attLine = m.stackAttentionLine(rows, events, now, w)
		notice := len(extraNotices)
		if attLine != "" {
			notice++
		}
		innerHeight = max(0, h-1-1-notice-2)

		servicesFocused := m.focus == 1 && m.stackPane == 0 && !m.railFocused
		inspectorFocused := m.focus == 1 && m.stackPane == 1 && !m.railFocused
		logsFocused := m.focus == 1 && (m.stackPane == 2 || m.stackLogsDock) && !m.railFocused
		showLogs := m.stackLogsDock || m.stackPane == 2
		showEvents := h >= 34 && !showLogs && !m.stackZoom && len(events) > 0
		if m.stackZoom {
			showEvents = false
		}
		showHealth, showCheck, showApproval := false, false, false
		if contentWidth >= 120 {
			for _, row := range rows {
				if row.health != "" {
					showHealth = true
				}
				if row.checkKnown {
					showCheck = true
				}
			}
		}
		for _, row := range rows {
			if row.approval != "" {
				showApproval = true
				break
			}
		}
		cols := stackTableColumnsFor(contentWidth, showHealth, showCheck, showApproval)

		if selected != nil {
			inspectorRows = m.stackInspectorRows(*selected, observed)
		}
		inspectorAllLines := stackInspectorLines(inspectorRows, contentWidth)

		logRows := []string{}
		if showLogs {
			logRows = m.stackLogLines()
		}

		budget := innerHeight
		maxInspector := len(inspectorAllLines)
		maxLogs := 0
		if showLogs {
			if m.stackZoom {
				maxLogs = len(logRows)
			} else if w < 100 || h <= 24 {
				maxLogs = min(1, len(logRows))
			} else {
				maxLogs = min(3, len(logRows))
			}
		}
		if m.stackZoom {
			switch m.stackPane {
			case 1:
				maxInspector = min(len(inspectorAllLines), max(0, budget-1))
				maxLogs = 0
			case 2:
				maxLogs = min(len(logRows), max(0, budget-1))
				maxInspector = 0
			default:
				maxInspector, maxLogs = 0, 0
			}
		} else if h <= 24 {
			maxInspector = min(maxInspector, 5)
		}

		kpiRows := 0
		if !(m.stackZoom && m.stackPane != 0) {
			kpiRows = 1
		}
		tableHeaderRows := 0
		if !(m.stackZoom && m.stackPane != 0) {
			tableHeaderRows = 1
		}
		inspectorShown := maxInspector > 0 || (!m.stackZoom && selected != nil)
		inspectorSepRows := 0
		if inspectorShown {
			inspectorSepRows = 1
		}
		logsSepRows := 0
		if showLogs && !(m.stackZoom && m.stackPane == 0) && (maxLogs > 0 || m.stackZoom) {
			logsSepRows = 1
		}
		fixed := kpiRows + tableHeaderRows + inspectorSepRows + maxInspector + logsSepRows + maxLogs
		available := max(0, budget-fixed)

		placeholder := false
		visibleRows := 0
		eventsShown := 0
		eventSepUsed := 0
		if m.stackZoom && m.stackPane != 0 {
			visibleRows, eventsShown = 0, 0
		} else if len(rows) == 0 {
			if available > 0 {
				placeholder = true
				available--
			}
		} else if showEvents && len(events) > 0 && len(rows)+2 <= available {
			visibleRows = len(rows)
			eventSepUsed = 1
			eventsShown = min(len(events), max(0, available-visibleRows-eventSepUsed))
			if eventsShown == 0 {
				eventSepUsed = 0
			}
		} else {
			visibleRows = min(len(rows), available)
		}
		start := operatorVisibleStart(m.row, len(rows), max(1, visibleRows))
		if visibleRows == 0 {
			start = 0
		}

		if !(m.stackZoom && m.stackPane != 0) {
			kpi := m.stackKPI(rows)
			content = append(content, m.stackKPIStyledLine(kpi, contentWidth))
			header := stackTableHeader(cols, showHealth, showCheck, showApproval)
			content = append(content, header)
			if len(rows) == 0 {
				if placeholder {
					placeholderText := "No services observed."
					if m.services.Truncated {
						placeholderText = "No listed services; more services exist."
					} else if !m.services.Complete {
						placeholderText = "No services on this page; more may exist."
					}
					content = append(content, stackPad(operatorPlainStyle.Foreground(operatorMuted), " "+placeholderText, contentWidth))
				}
			} else {
				for i := 0; i < visibleRows && start+i < len(rows); i++ {
					row := rows[start+i]
					style := operatorPlainStyle
					nameBold := false
					if servicesFocused && start+i == m.row {
						style = operatorPlainStyle.Background(operatorFocusBG)
						nameBold = true
					}
					stateCell := ""
					if row.state != "" {
						stateCell = row.glyph + " " + row.state
						if operatorASCII {
							stateCell = strings.NewReplacer("●", "*", "■", "#", "✕", "x").Replace(stateCell)
						}
					}
					name := operatorText(row.service.ServiceID)
					if m.favoriteLabel(row.service.ServiceID, row.service.Generation) == "true" {
						star := "★ "
						if operatorASCII {
							star = "* "
						}
						name = star + name
					}
					line := stackTableRowLine(style, name, row.approval, stateCell, row.uptime, row.port, row.health, row.check, row.approvalColor, row.stateColor, cols, nameBold)
					content = append(content, line)
				}
			}
		}
		if inspectorShown {
			title := "Inspector"
			if selected != nil {
				id := operatorText(selected.service.ServiceID)
				title = "Inspector · " + id
				if name := strings.TrimSpace(operatorText(selected.service.DisplayName)); name != "" && name != id {
					title += " · " + name
				}
			}
			if m.stackZoom {
				title += " · zoomed"
			}
			idx := len(content)
			content = append(content, "")
			seps[idx] = ui.ServiceSeparator{Title: title, Focused: inspectorFocused}
			for i := 0; i < maxInspector && i < len(inspectorAllLines); i++ {
				content = append(content, inspectorAllLines[i])
			}
		}
		if logsSepRows > 0 {
			title := "Logs"
			if id := m.workspaceService(); id != "" {
				title += " · " + operatorText(id)
			}
			if m.stackZoom {
				title += " · zoomed"
			}
			idx := len(content)
			content = append(content, "")
			seps[idx] = ui.ServiceSeparator{Title: title, Focused: logsFocused}
			rowsToShow := logRows
			if len(rowsToShow) > maxLogs {
				rowsToShow = rowsToShow[len(rowsToShow)-maxLogs:]
			}
			for _, line := range rowsToShow {
				content = append(content, stackPlainLine(operatorPlainStyle, " "+line, contentWidth))
			}
		}
		if eventSepUsed > 0 && eventsShown > 0 {
			idx := len(content)
			content = append(content, "")
			seps[idx] = ui.ServiceSeparator{Title: "Recent events", Focused: false}
			agoWidth := 10
			for i := 0; i < eventsShown; i++ {
				agoWidth = max(agoWidth, min(13, ansi.StringWidth(operatorRelativeAgo(now, events[i].at))))
			}
			for i := 0; i < eventsShown; i++ {
				event := events[i]
				ago := operatorRelativeAgo(now, event.at)
				content = append(content, stackEventLine(event, ago, contentWidth, agoWidth, event.danger && i == 0))
			}
		}
		for len(content) < innerHeight {
			content = append(content, operatorRender(operatorPlainStyle, strings.Repeat(" ", contentWidth)))
		}
	}

	if len(content) > innerHeight {
		content = content[:innerHeight]
	}
	for len(content) < innerHeight {
		content = append(content, operatorRender(operatorPlainStyle, strings.Repeat(" ", contentWidth)))
	}

	subview := "Services"
	if m.journey == "graph" {
		subview = "Graph"
	}
	topRight := subview
	if m.stackZoom && m.stackPane == 1 {
		topRight = "Inspector · zoomed"
	} else if m.stackZoom && m.stackPane == 2 {
		topRight = "Logs · zoomed"
	} else if m.stackZoom && m.stackPane == 0 {
		topRight = "Services · zoomed"
	}
	servicesFocused := m.focus == 1 && m.stackPane == 0 && !m.railFocused

	hints, help := m.stackFooterHints(link, selected, centered == false && m.stackServiceOpenAvailable())
	var notice []string
	if attLine != "" {
		notice = append(notice, attLine)
	}
	notice = append(notice, extraNotices...)
	return m.renderL1Frame("Stack", subview, topRight, link, content, seps, servicesFocused, hints, help, notice)
}

type stackInspectorKV struct {
	key     string
	value   string
	color   lipgloss.Color
	oneLine bool
}

func (m operatorModel) stackInspectorRows(row stackScreenRow, observed time.Time) []stackInspectorKV {
	values := []stackInspectorKV{}
	if row.state != "" {
		state := row.glyph + " " + row.state
		if operatorASCII {
			state = strings.NewReplacer("●", "*", "■", "#", "✕", "x").Replace(state)
		}
		values = append(values, stackInspectorKV{"State", state, row.stateColor, false})
	}
	if row.health != "" {
		values = append(values, stackInspectorKV{"Health", row.health, row.healthColor, false})
	}
	if row.startedKnown {
		ago := operatorRelativeAgo(observed, row.started)
		if ago == "now" {
			ago = "just now"
		}
		values = append(values, stackInspectorKV{"Started", ago, operatorTextColor, false})
	}
	if row.uptime != "" {
		values = append(values, stackInspectorKV{"Uptime", row.uptime, operatorTextColor, false})
	}
	if len(row.ports) > 0 {
		values = append(values, stackInspectorKV{"Ports", strings.Join(row.ports, "/"), operatorTextColor, false})
	} else if row.port != "" {
		values = append(values, stackInspectorKV{"Ports", row.port, operatorTextColor, false})
	}
	if row.restarts != "" {
		values = append(values, stackInspectorKV{"Restarts", row.restarts, operatorTextColor, false})
	}
	if row.version != "" {
		values = append(values, stackInspectorKV{"Version", row.version, operatorTextColor, true})
	}
	if row.description != "" {
		values = append(values, stackInspectorKV{"Description", row.description, operatorMuted, true})
	}
	if row.checkKnown {
		color := operatorGreen
		if !row.checkPassed {
			color = operatorCoral
		}
		values = append(values, stackInspectorKV{"Last check", row.check, color, false})
	}
	if status, ok := m.serviceTrustStatus(row.service.ServiceID); ok {
		if label, tone := approvalStatusLabel(status.ApprovalStatus); label != "" {
			values = append(values, stackInspectorKV{"Approval", label, approvalToneColor(tone), false})
		}
		expiry := api.EvaluateCertificateExpiry(status.CertExpiresAt, m.trustNow())
		if status.CertExpiresAt != "" {
			values = append(values, stackInspectorKV{"Certificate", expiry.Label, expiryStatusColor(expiry.Status), false})
		}
		publisher := strings.TrimSpace(operatorText(status.PublisherName))
		publisherID := strings.TrimSpace(operatorText(status.PublisherID))
		if publisher != "" && publisherID != "" && publisher != publisherID {
			values = append(values, stackInspectorKV{"Publisher", publisher + " (" + publisherID + ")", operatorTextColor, false})
		} else if publisher != "" {
			values = append(values, stackInspectorKV{"Publisher", publisher, operatorTextColor, false})
		} else if publisherID != "" {
			values = append(values, stackInspectorKV{"Publisher", publisherID, operatorTextColor, false})
		}
		if fingerprint := strings.TrimSpace(operatorText(status.Fingerprint)); fingerprint != "" {
			values = append(values, stackInspectorKV{"Fingerprint", fingerprint, operatorTextColor, true})
		}
	}
	return values
}

const stackInspectorLabelWidth = 14

func stackInspectorCellLines(kv stackInspectorKV, cellWidth int) []string {
	if cellWidth <= 0 {
		return nil
	}
	labelWidth := min(stackInspectorLabelWidth, max(1, cellWidth/3))
	valueWidth := max(1, cellWidth-labelWidth)
	labelStyle := operatorPlainStyle.Foreground(operatorMuted)
	valueStyle := operatorPlainStyle.Foreground(kv.color)
	value := operatorText(kv.value)
	var valueLines []string
	if kv.oneLine {
		valueLines = []string{ansi.Truncate(value, valueWidth, "…")}
	} else {
		valueLines = wrapPlainWords(value, valueWidth)
	}
	if len(valueLines) == 0 {
		valueLines = []string{""}
	}
	out := make([]string, 0, len(valueLines))
	for i, line := range valueLines {
		label := ""
		if i == 0 {
			label = kv.key
		}
		out = append(out, stackPad(labelStyle, label, labelWidth)+stackPad(valueStyle, line, valueWidth))
	}
	return out
}

func stackInspectorLines(rows []stackInspectorKV, width int) []string {
	if len(rows) == 0 || width <= 0 {
		return nil
	}
	if width >= 100 && len(rows) > 1 {
		const lead, gap = 1, 1
		colWidth := max(1, (width-lead-gap)/2)
		out := []string{}
		for i := 0; i < len(rows); i += 2 {
			left := stackInspectorCellLines(rows[i], colWidth)
			right := []string{}
			if i+1 < len(rows) {
				right = stackInspectorCellLines(rows[i+1], colWidth)
			}
			height := max(len(left), len(right))
			blank := operatorRender(operatorPlainStyle, strings.Repeat(" ", colWidth))
			for line := 0; line < height; line++ {
				leftLine, rightLine := blank, blank
				if line < len(left) {
					leftLine = left[line]
				}
				if line < len(right) {
					rightLine = right[line]
				}
				out = append(out, operatorRender(operatorPlainStyle, " ")+leftLine+operatorRender(operatorPlainStyle, " ")+rightLine)
			}
		}
		return out
	}
	cellWidth := max(1, width-1)
	out := []string{}
	for _, kv := range rows {
		for _, line := range stackInspectorCellLines(kv, cellWidth) {
			out = append(out, operatorRender(operatorPlainStyle, " ")+line)
		}
	}
	return out
}

func stackPlainLine(style lipgloss.Style, text string, width int) string {
	text = ansi.Truncate(operatorText(text), width, "…")
	return operatorRender(style, text) + operatorRender(style, strings.Repeat(" ", max(0, width-ansi.StringWidth(text))))
}

func stackEventLine(event stackScreenEvent, ago string, width, agoWidth int, danger bool) string {
	const serviceWidth = 14
	base := operatorPlainStyle
	agoStyle := base.Foreground(operatorMuted)
	serviceStyle := base
	messageStyle := base.Foreground(operatorMuted)
	if danger {
		dangerStyle := base.Foreground(operatorCoral)
		agoStyle, serviceStyle, messageStyle = dangerStyle, dangerStyle, dangerStyle
	}
	line := operatorRender(base, " ")
	line += stackPad(agoStyle, ago, agoWidth)
	line += operatorRender(base, "  ")
	line += stackPad(serviceStyle, operatorText(event.service), serviceWidth)
	line += operatorRender(base, "  ")
	messageWidth := max(1, width-1-agoWidth-2-serviceWidth-2)
	message := ansi.Truncate(operatorText(event.message), messageWidth, "…")
	line += operatorRender(messageStyle, message)
	used := ansi.StringWidth(line)
	if used < width {
		line += operatorRender(base, strings.Repeat(" ", width-used))
	}
	return line
}

func (m operatorModel) stackKPI(rows []stackScreenRow) []string {
	parts := []string{fmt.Sprintf("%d services", len(rows))}
	if len(rows) == 1 {
		parts[0] = "1 service"
	}
	running, stopped, failing := 0, 0, 0
	for _, row := range rows {
		switch row.state {
		case "running":
			running++
		case "stopped":
			stopped++
		case "failing":
			failing++
		}
	}
	if running > 0 {
		parts = append(parts, fmt.Sprintf("%d running", running))
	}
	if stopped > 0 {
		parts = append(parts, fmt.Sprintf("%d stopped", stopped))
	}
	if failing > 0 {
		parts = append(parts, fmt.Sprintf("%d failing", failing))
	}
	return parts
}

func (m operatorModel) stackKPIStyledLine(parts []string, width int) string {
	if len(parts) == 0 {
		return operatorRender(operatorPlainStyle, strings.Repeat(" ", width))
	}
	line := operatorRender(operatorPlainStyle, " ")
	for i, part := range parts {
		if i > 0 {
			line += operatorRender(operatorPlainStyle.Foreground(operatorMuted), " · ")
		}
		style := operatorPlainStyle.Foreground(operatorMuted)
		if strings.HasSuffix(part, " failing") {
			style = operatorPlainStyle.Foreground(operatorCoral)
		}
		line += operatorRender(style, part)
	}
	return line + operatorRender(operatorPlainStyle, strings.Repeat(" ", max(0, width-ansi.StringWidth(line))))
}

func stackTableHeader(cols stackTableColumns, showHealth, showCheck, showApproval bool) string {
	style := operatorPlainStyle.Foreground(operatorMuted).Bold(true)
	line := operatorRender(style, strings.Repeat(" ", cols.inset))
	line += stackPad(style, "NAME", cols.name)
	if showApproval {
		line += stackPad(style, "TRUST", cols.approval)
	}
	if showHealth {
		line += stackPad(style, "HEALTH", cols.health)
	}
	line += stackPad(style, "STATE", cols.state)
	if showCheck {
		line += stackPad(style, "CHECK", cols.check)
	}
	line += stackPad(style, "UPTIME", cols.uptime)
	if cols.port > 1 {
		line += stackPad(style, "PORT", cols.port-1) + operatorRender(style, " ")
	} else {
		line += stackPad(style, "PORT", cols.port)
	}
	return line
}

func (m operatorModel) stackLogLines() []string {
	workspace := m.currentWorkspace()
	if len(workspace.Logs) == 0 {
		if workspace.InFlight {
			return []string{"Reading recent logs…"}
		}
		if workspace.LogsLoaded {
			return []string{"No logs yet in this observation."}
		}
		return []string{"No log access for this observation."}
	}
	rows := make([]string, 0, len(workspace.Logs))
	for _, r := range workspace.Logs {
		rows = append(rows, operatorText(r.Time)+" "+operatorText(r.Stream)+" "+operatorText(r.Text))
	}
	return rows
}

func (m operatorModel) stackScreenEligible() bool {
	return m.journey == "overview" && m.navigationLevel() == 1 &&
		!m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired
}
