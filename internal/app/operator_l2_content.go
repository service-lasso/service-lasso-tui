package app

import (
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type serviceKV struct {
	label string
	value string
	dim   bool
}

type serviceActionOption struct {
	label string
	state string
}

func serviceJoinLabels(labels []string) string {
	if len(labels) == 0 {
		return ""
	}
	if len(labels) == 1 {
		return labels[0]
	}
	if len(labels) == 2 {
		return labels[0] + " and " + labels[1]
	}
	return strings.Join(labels[:len(labels)-1], ", ") + " and " + labels[len(labels)-1]
}

func serviceUnsupportedActionSentence(actions []serviceActionOption) string {
	unsupported := []string{}
	for _, action := range actions {
		if action.state == "unsupported by this runtime" {
			unsupported = append(unsupported, action.label)
		}
	}
	if len(unsupported) == 0 {
		return "Actions are not supported by this runtime."
	}
	remaining := append([]string(nil), unsupported...)
	hasAllCore := true
	for _, core := range []string{"Start", "Stop", "Restart"} {
		found := false
		for i, label := range remaining {
			if label == core {
				remaining = append(remaining[:i], remaining[i+1:]...)
				found = true
				break
			}
		}
		if !found {
			hasAllCore = false
			break
		}
	}
	if hasAllCore {
		sentence := "Start, stop and restart are not supported by this runtime"
		if len(remaining) > 0 {
			lower := make([]string, len(remaining))
			for i, label := range remaining {
				lower[i] = strings.ToLower(label)
			}
			verb := "are"
			if len(lower) == 1 {
				verb = "is"
			}
			sentence += "; " + serviceJoinLabels(lower) + " " + verb + " also not supported"
		}
		return sentence + "."
	}
	lower := make([]string, len(unsupported))
	for i, label := range unsupported {
		lower[i] = strings.ToLower(label)
	}
	verb := "are"
	if len(lower) == 1 {
		verb = "is"
	}
	sentence := serviceJoinLabels(lower) + " " + verb + " not supported by this runtime."
	return strings.ToUpper(sentence[:1]) + sentence[1:]
}

func serviceHeading(text string) string {
	return operatorRender(operatorBaseStyle.Bold(true).Foreground(operatorTeal), text)
}

func serviceAccentHeading(text string) string {
	return serviceHeading(text)
}

func serviceDim(text string) string {
	return operatorRender(operatorBaseStyle.Foreground(operatorMuted), text)
}

func serviceNormal(text string) string {
	return operatorRender(operatorBaseStyle, text)
}

func serviceEmptyLines(text string, width int) []string {
	parts := wrapPlainWords(text, width)
	for i := range parts {
		parts[i] = serviceDim(parts[i])
	}
	return parts
}

func servicePageEmpty(noun string, complete, truncated bool) string {
	if !complete || truncated {
		return "No " + noun + " on loaded pages; observation incomplete."
	}
	return "No " + noun + " reported."
}

func padServiceLine(text string, width int) string {
	if width <= 0 {
		return ""
	}
	w := ansi.StringWidth(text)
	if w > width {
		text = ansi.Truncate(text, width, "")
		w = ansi.StringWidth(text)
	}
	if w < width {
		text += strings.Repeat(" ", width-w)
	}
	return text
}

func padServiceCell(text string, width int) string {
	if width <= 0 {
		return ""
	}
	w := ansi.StringWidth(text)
	if w >= width {
		return text
	}
	return text + strings.Repeat(" ", width-w)
}

func prefixPieces(prefix string, pieces []string) []string {
	out := make([]string, len(pieces))
	for i, piece := range pieces {
		out[i] = prefix + piece
	}
	return out
}

func wrapPlainWords(text string, width int) []string {
	if width <= 0 {
		return []string{text}
	}
	if text == "" {
		return []string{""}
	}
	if ansi.StringWidth(text) <= width {
		return []string{text}
	}
	out := []string{}
	for _, para := range strings.Split(text, "\n") {
		leading := para[:len(para)-len(strings.TrimLeft(para, " \t"))]
		body := strings.TrimSpace(para)
		if body == "" {
			out = append(out, "")
			continue
		}
		words := strings.Fields(body)
		line := ""
		flush := func() {
			if line != "" {
				out = append(out, leading+line)
				line = ""
			}
		}
		splitWord := func(word string) []string {
			limit := max(1, width-ansi.StringWidth(leading))
			if ansi.StringWidth(word) <= limit {
				return []string{word}
			}
			return strings.Split(ansi.Wrap(word, limit, "/·,;:-_."), "\n")
		}
		for _, word := range words {
			if line == "" {
				pieces := splitWord(word)
				out = append(out, prefixPieces(leading, pieces[:len(pieces)-1])...)
				line = pieces[len(pieces)-1]
				continue
			}
			candidate := line + " " + word
			if ansi.StringWidth(candidate) <= width-ansi.StringWidth(leading) {
				line = candidate
				continue
			}
			flush()
			pieces := splitWord(word)
			out = append(out, prefixPieces(leading, pieces[:len(pieces)-1])...)
			line = pieces[len(pieces)-1]
		}
		if line != "" {
			out = append(out, leading+line)
		}
	}
	if len(out) == 0 {
		return []string{""}
	}
	return out
}

func wrapServiceLine(line string, width int) []string {
	if width <= 0 || ansi.StringWidth(line) <= width {
		return []string{line}
	}
	if strings.Contains(line, "\x1b") {
		parts := strings.Split(ansi.Wrap(line, width, ""), "\n")
		out := make([]string, 0, len(parts))
		for _, part := range parts {
			if ansi.StringWidth(part) > width {
				part = ansi.Truncate(part, width, "")
			}
			out = append(out, part)
		}
		return out
	}
	return wrapPlainWords(line, width)
}

func serviceKVGrid(entries []serviceKV, width int) []string {
	if len(entries) == 0 {
		return nil
	}
	labelWidth := 0
	for _, entry := range entries {
		labelWidth = max(labelWidth, ansi.StringWidth(entry.label))
	}
	labelWidth = min(labelWidth, max(1, width/2))
	valueWidth := max(1, width-labelWidth-2)
	lines := []string{}
	for _, entry := range entries {
		labels := wrapPlainWords(entry.label, max(1, labelWidth))
		value := entry.value
		dimValue := entry.dim
		if strings.TrimSpace(value) == "" {
			value = "Not reported"
			dimValue = true
		}
		values := wrapPlainWords(value, valueWidth)
		count := max(len(labels), len(values))
		for i := 0; i < count; i++ {
			label, val := "", ""
			if i < len(labels) {
				label = labels[i]
			}
			if i < len(values) {
				val = values[i]
			}
			line := operatorRender(operatorBaseStyle.Foreground(operatorMuted), padServiceCell(label, labelWidth)) + "  "
			if dimValue || strings.TrimSpace(val) == "—" {
				line += serviceDim(val)
			} else {
				line += serviceNormal(val)
			}
			lines = append(lines, strings.TrimRight(line, " "))
		}
	}
	return lines
}

func serviceAccessColumn(actorValue string, permissions []string, width int) int {
	extent := max(ansi.StringWidth("ACTOR"), ansi.StringWidth(actorValue))
	for _, permission := range permissions {
		extent = max(extent, ansi.StringWidth(permission))
	}
	return min(max(8, extent+2), max(1, width/2))
}

func serviceFactFields(leftLabel, leftValue string, leftDim bool, rightLabel, rightValue string, rightDim bool, col, width int) []string {
	leftWidth := max(1, col-2)
	rightWidth := max(1, width-col)
	leftLines := wrapPlainWords(leftValue, leftWidth)
	rightLines := wrapPlainWords(rightValue, rightWidth)
	labelLine := operatorRender(operatorBaseStyle.Foreground(operatorMuted), padServiceCell(leftLabel, col))
	if rightLabel != "" {
		labelLine += operatorRender(operatorBaseStyle.Foreground(operatorMuted), rightLabel)
	}
	lines := []string{strings.TrimRight(labelLine, " ")}
	count := max(len(leftLines), len(rightLines))
	for i := 0; i < count; i++ {
		left, right := "", ""
		if i < len(leftLines) {
			left = leftLines[i]
		}
		if i < len(rightLines) {
			right = rightLines[i]
		}
		line := ""
		if leftDim || strings.TrimSpace(left) == "—" {
			line += serviceDim(left)
		} else {
			line += serviceNormal(left)
		}
		line = padServiceCell(line, col)
		if rightLabel != "" {
			if rightDim || strings.TrimSpace(right) == "—" {
				line += serviceDim(right)
			} else {
				line += serviceNormal(right)
			}
		}
		lines = append(lines, strings.TrimRight(line, " "))
	}
	return lines
}

func servicePermissionGrid(permissions []string, col, width int) []string {
	if len(permissions) == 0 {
		return serviceEmptyLines("No runtime permissions reported.", width)
	}
	longest := 0
	for _, permission := range permissions {
		longest = max(longest, ansi.StringWidth(permission))
	}
	col = max(1, col)
	if longest+1 > col {
		lines := make([]string, 0, len(permissions))
		for _, permission := range permissions {
			lines = append(lines, serviceNormal(permission))
		}
		return lines
	}
	lines := []string{}
	for i := 0; i < len(permissions); i += 2 {
		line := serviceNormal(padServiceCell(permissions[i], col))
		if i+1 < len(permissions) {
			line += serviceNormal(permissions[i+1])
		}
		lines = append(lines, strings.TrimRight(line, " "))
	}
	return lines
}

func (m operatorModel) serviceCursor(index int) string {
	if m.focus == 1 && m.row == index {
		return operatorRender(operatorFocusStyle, "> ")
	}
	return "  "
}

func serviceActionLine(marker, label, value string, labelWidth, width int) []string {
	valueWidth := max(1, width-2-labelWidth-2)
	labels := wrapPlainWords(label, max(1, labelWidth))
	values := wrapPlainWords(value, valueWidth)
	if strings.TrimSpace(value) == "" {
		values = []string{""}
	}
	count := max(len(labels), len(values))
	lines := make([]string, 0, count)
	for i := 0; i < count; i++ {
		prefix := strings.Repeat(" ", 2+labelWidth+2)
		if i == 0 {
			prefix = marker
		}
		lab, val := "", ""
		if i < len(labels) {
			lab = labels[i]
		}
		if i < len(values) {
			val = values[i]
		}
		line := prefix + serviceDim(padServiceCell(lab, labelWidth)) + "  " + serviceNormal(val)
		lines = append(lines, strings.TrimRight(line, " "))
	}
	return lines
}

func serviceLabelWidth(labels []string) int {
	width := 0
	for _, label := range labels {
		width = max(width, ansi.StringWidth(label))
	}
	return min(max(6, width), 22)
}

func operatorQuietSnapshotStatus(snapshot, expiry string, complete, stale, truncated bool, next *string) string {
	if snapshot == "" {
		return ""
	}
	if stale || operatorSnapshotExpired(expiry, time.Now()) {
		return "Snapshot stale · F5 refresh"
	}
	if truncated {
		if next != nil {
			return "Truncated snapshot · n Load more"
		}
		return "Truncated snapshot"
	}
	if next != nil || !complete {
		if next != nil {
			return "Partial snapshot · n Load more"
		}
		return "Partial snapshot"
	}
	return "Snapshot complete"
}

func (m operatorModel) serviceQuietSnapshotLine() string {
	if !m.pageSelectionCurrent() {
		return ""
	}
	var snapshot, expiry string
	var complete, stale, truncated bool
	var next *string
	switch m.journey {
	case "service_access":
		snapshot, expiry, complete, stale, truncated, next = m.serviceSecurity.Snapshot, m.serviceSecurity.Expiry, m.serviceSecurity.Complete, m.serviceSecurity.Stale, m.serviceSecurity.Truncated, m.serviceSecurity.Next
	case "service_secrets":
		snapshot, expiry, complete, stale, truncated, next = m.serviceBroker.Snapshot, m.serviceBroker.Expiry, m.serviceBroker.Complete, m.serviceBroker.Stale, m.serviceBroker.Truncated, m.serviceBroker.Next
	case "endpoints":
		snapshot, expiry, complete, stale, truncated, next = m.endpoints.Snapshot, m.endpoints.Expiry, m.endpoints.Complete, m.endpoints.Stale, m.endpoints.Truncated, m.endpoints.Next
	case "variables":
		snapshot, expiry, complete, stale, truncated, next = m.variables.Snapshot, m.variables.Expiry, m.variables.Complete, m.variables.Stale, m.variables.Truncated, m.variables.Next
	case "health_history":
		snapshot, expiry, complete, stale, truncated, next = m.health.Snapshot, m.health.Expiry, m.health.Complete, m.health.Stale, m.health.Truncated, m.health.Next
	case "history":
		snapshot, expiry, complete, stale, truncated, next = m.history.Snapshot, m.history.Expiry, m.history.Complete, m.history.Stale, m.history.Truncated, m.history.Next
	case "recovery":
		snapshot, expiry, complete, stale, truncated, next = m.recoveryHistory.Snapshot, m.recoveryHistory.Expiry, m.recoveryHistory.Complete, m.recoveryHistory.Stale, m.recoveryHistory.Truncated, m.recoveryHistory.Next
	}
	status := operatorQuietSnapshotStatus(snapshot, expiry, complete, stale, truncated, next)
	if status == "" {
		return ""
	}
	return serviceDim(status)
}

func (m operatorModel) appendServiceSnapshot(lines []string, width int) []string {
	if line := m.serviceQuietSnapshotLine(); line != "" {
		if len(lines) > 0 && strings.TrimSpace(ansi.Strip(lines[len(lines)-1])) != "" {
			lines = append(lines, "")
		}
		for _, part := range wrapServiceLine(line, width) {
			lines = append(lines, part)
		}
	}
	return lines
}

func serviceFactValue(value string) (string, bool) {
	trimmed := strings.TrimSpace(value)
	switch strings.ToLower(trimmed) {
	case "", "not_reported", "unreported", "not reported":
		return "Not reported", true
	case "unknown", "unavailable":
		return "Unavailable", true
	}
	return operatorText(strings.ReplaceAll(trimmed, "_", " ")), false
}

func serviceFactKV(label, value string) serviceKV {
	display, dim := serviceFactValue(value)
	return serviceKV{label: label, value: display, dim: dim}
}

func serviceConciseActionState(state string) string {
	trimmed := strings.TrimSpace(state)
	lower := strings.ToLower(trimmed)
	switch {
	case trimmed == "" || lower == "unknown" || strings.Contains(lower, "not reported"):
		return "not reported"
	case trimmed == api.OperatorMessage("unsupported_capability") || lower == "unsupported":
		return "unsupported by this runtime"
	}
	return trimmed
}

func (m operatorModel) serviceAccessContent(width int) []string {
	lines := []string{serviceHeading("Service access"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current service access observation unavailable.", width)...)
	}
	actor := ""
	permissions := []string{}
	for _, row := range m.serviceSecurity.Rows {
		if row.Actor != nil {
			actor = operatorText(strings.TrimSpace(row.Actor.ActorKind))
			if actor == "?" {
				actor = ""
			}
			permissions = append(permissions, row.Actor.Permissions...)
			break
		}
	}
	actorValue, actorDim := actor, false
	if actorValue == "" {
		actorValue, actorDim = "Not reported", true
	}
	col := serviceAccessColumn(actorValue, permissions, width)
	lines = append(lines, serviceFactFields("ACTOR", actorValue, actorDim, "SERVICE GRANTS", "Unreported", true, col, width)...)
	lines = append(lines, "", serviceAccentHeading("Runtime permissions"), "")
	if len(permissions) == 0 {
		lines = append(lines, serviceEmptyLines("No runtime permissions reported.", width)...)
	} else {
		lines = append(lines, servicePermissionGrid(permissions, col, width)...)
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceSecretsContent(width int) []string {
	lines := []string{serviceHeading("Service secrets"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current service secrets observation unavailable.", width)...)
	}
	lines = append(lines, serviceKVGrid([]serviceKV{{label: "Service grants", value: "Unreported", dim: true}}, width)...)
	lines = append(lines, "", serviceAccentHeading("References"), "")
	count := 0
	for _, row := range m.serviceBroker.Rows {
		if !slices.Contains(row.ServiceIDs, m.service) {
			continue
		}
		if count > 0 {
			lines = append(lines, "")
		}
		count++
		entries := []serviceKV{
			{label: "Reference", value: operatorText(row.Ref)},
			{label: "Provider", value: operatorText(row.Provider)},
			{label: "Namespace", value: operatorText(row.Namespace)},
			{label: "Status", value: operatorText(row.Status)},
		}
		lines = append(lines, serviceKVGrid(entries, width)...)
	}
	if count == 0 {
		message := "No references reported for this service in this snapshot."
		if !m.serviceBroker.Complete || m.serviceBroker.Truncated {
			message = "No matching references on loaded pages; inventory incomplete."
		}
		lines = append(lines, serviceEmptyLines(message, width)...)
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceOverviewContent(width int) []string {
	lines := []string{serviceHeading("Service overview"), ""}
	if m.detail == nil {
		return append(lines, serviceEmptyLines("No service overview reported.", width)...)
	}
	s := m.detail.Summary
	statusEntries := []serviceKV{}
	addFact := func(label, value string) {
		statusEntries = append(statusEntries, serviceFactKV(label, value))
	}
	process := s.Running
	switch strings.ToLower(strings.TrimSpace(process)) {
	case "yes":
		process = "Running"
	case "no":
		process = "Stopped"
	}
	addFact("Process", process)
	health := s.HealthStatus
	addFact("Health", health)
	addFact("Installed", s.Installed)
	addFact("Configured", s.Configured)
	addFact("Updates", s.UpdateStatus)
	w := m.currentWorkspace()
	if w.Runtime != nil {
		if w.Runtime.UptimeMS != nil {
			statusEntries = append(statusEntries, serviceKV{label: "Uptime", value: stackUptime(w.Runtime.UptimeMS, "")})
		}
		if w.Runtime.RestartCount != nil {
			statusEntries = append(statusEntries, serviceKV{label: "Restarts", value: fmt.Sprint(*w.Runtime.RestartCount)})
		}
	}
	lines = append(lines, serviceKVGrid(statusEntries, width)...)
	if m.approvalNotice != "" {
		lines = append(lines, "", serviceNormal("Approval: "+m.approvalNotice))
	}
	if trustLines := m.serviceTrustSummaryLines(width); len(trustLines) > 0 {
		lines = append(lines, "", serviceAccentHeading("Trust & approval"), "")
		lines = append(lines, trustLines...)
	}
	lines = append(lines, "", serviceAccentHeading("Endpoints & dependencies"), "")
	endpointEntries := []serviceKV{}
	if len(m.detail.Endpoints) == 0 {
		endpointEntries = append(endpointEntries, serviceKV{label: "Endpoints", value: "No endpoints reported.", dim: true})
	} else {
		for _, endpoint := range m.detail.Endpoints {
			port := "Not reported"
			if endpoint.Port != nil {
				port = strconv.Itoa(*endpoint.Port)
			}
			value := operatorText(endpoint.Label) + " · " + operatorText(endpoint.Protocol) + " · " + port
			if availability := opAvailabilityReason(endpoint.Availability); availability != "" && availability != "available" {
				value += " · " + availability
			}
			endpointEntries = append(endpointEntries, serviceKV{label: "Endpoint", value: value})
		}
	}
	if len(m.detail.Dependencies) == 0 {
		endpointEntries = append(endpointEntries, serviceKV{label: "Dependencies", value: "No dependencies reported.", dim: true})
	} else {
		for _, dependency := range m.detail.Dependencies {
			value := operatorText(dependency.FromServiceID) + " → " + operatorText(dependency.ToServiceID) + " · " + operatorText(strings.ReplaceAll(dependency.State, "_", " "))
			endpointEntries = append(endpointEntries, serviceKV{label: "Dependency", value: value})
		}
	}
	if role := operatorText(strings.TrimSpace(m.detail.Provider.Role)); role != "" && role != "unknown" {
		value := role
		if !m.detail.Provider.Availability.Available {
			value += " · " + operatorReason(m.detail.Provider.Availability)
		}
		endpointEntries = append(endpointEntries, serviceKV{label: "Provider", value: value})
	}
	lines = append(lines, serviceKVGrid(endpointEntries, width)...)
	lines = append(lines, "", serviceAccentHeading("Actions"), "")
	actions := []serviceActionOption{
		{"Start", serviceConciseActionState(m.workspaceActionState("service_start"))},
		{"Stop", serviceConciseActionState(m.workspaceActionState("service_stop"))},
		{"Restart", serviceConciseActionState(m.workspaceActionState("service_restart"))},
		{"Reload", serviceConciseActionState(m.workspaceActionState("service_reload"))},
		{"Remove", serviceConciseActionState(m.workspaceActionState("service_remove_retain_data"))},
	}
	allSame, anyAvailable := true, false
	first := actions[0].state
	for _, action := range actions {
		if action.state != first {
			allSame = false
		}
		if action.state == "available" {
			anyAvailable = true
		}
	}
	if allSame && !anyAvailable {
		switch first {
		case "unsupported by this runtime":
			lines = append(lines, serviceNormal(serviceUnsupportedActionSentence(actions)))
		case "not reported", "—":
			lines = append(lines, serviceEmptyLines("Action availability is not reported.", width)...)
		default:
			lines = append(lines, serviceNormal(first))
		}
	} else {
		entries := make([]serviceKV, 0, len(actions))
		for _, action := range actions {
			entries = append(entries, serviceKV{label: action.label, value: action.state})
		}
		lines = append(lines, serviceKVGrid(entries, width)...)
	}
	lines = append(lines, "", serviceAccentHeading("Recent logs"))
	w = m.currentWorkspace()
	if len(w.Logs) == 0 {
		switch {
		case w.InFlight:
			lines = append(lines, serviceEmptyLines("Loading recent logs…", width)...)
		case w.LogsLoaded:
			lines = append(lines, serviceEmptyLines("No logs yet in this observation.", width)...)
		case strings.TrimSpace(w.LogsError) != "":
			lines = append(lines, serviceEmptyLines("Logs unavailable · "+operatorText(w.LogsError), width)...)
		default:
			lines = append(lines, serviceEmptyLines("Not reported.", width)...)
		}
	} else {
		for _, entry := range w.Logs {
			text := operatorText(entry.Text)
			if stream := strings.TrimSpace(operatorText(entry.Stream)); stream != "" {
				lines = append(lines, serviceDim(stream+"  ")+serviceNormal(text))
			} else {
				lines = append(lines, serviceNormal(text))
			}
		}
	}
	return lines
}

func (m operatorModel) serviceDetailContent(width int) []string {
	if m.detailTab == 1 {
		return m.serviceDependenciesContent(width)
	}
	if m.detailTab == 2 {
		return m.serviceDetailEndpointsContent(width)
	}
	if m.detailTab == 3 {
		lines := []string{serviceHeading("Terminal"), "", serviceNormal("Enter opens a read-only managed terminal attachment.")}
		return lines
	}
	return m.serviceOverviewContent(width)
}

func (m operatorModel) serviceDependenciesContent(width int) []string {
	lines := []string{serviceHeading("Dependencies"), ""}
	if m.detail == nil {
		return append(lines, serviceEmptyLines("No dependencies reported.", width)...)
	}
	lines = append(lines, serviceAccentHeading("Depends on"), "")
	if len(m.detail.Dependencies) == 0 {
		lines = append(lines, serviceEmptyLines("No dependencies reported.", width)...)
	} else {
		for _, edge := range m.detail.Dependencies {
			label := dependencyEdgeLabel(edge.FromServiceID, edge.State)
			lines = append(lines, serviceNormal(label))
		}
	}
	lines = append(lines, "", serviceAccentHeading("Dependents"), "")
	observation := m.dependencyGraph
	switch {
	case observation == nil:
		lines = append(lines, serviceEmptyLines("No dependents observation reported.", width)...)
	case observation.Scope != m.pageSelection() || observation.Err != nil:
		lines = append(lines, serviceEmptyLines("Dependent observation unavailable.", width)...)
	case observation.Graph.Stale || operatorSnapshotExpired(observation.Graph.Expiry, time.Now()):
		lines = append(lines, serviceEmptyLines("Dependent observation stale; refresh required.", width)...)
	default:
		count := 0
		for _, edge := range observation.Graph.Edges {
			if edge.FromServiceID == m.service {
				lines = append(lines, serviceNormal(dependencyEdgeLabel(edge.ToServiceID, edge.State)))
				count++
			}
		}
		if count == 0 {
			lines = append(lines, serviceEmptyLines("No dependents reported.", width)...)
		}
	}
	return lines
}

func (m operatorModel) serviceEndpointEntries(rows []api.OperatorEndpoint, width int) []string {
	lines := []string{}
	if len(rows) == 0 {
		return serviceEmptyLines("No endpoints reported.", width)
	}
	labels := make([]string, len(rows))
	for i, row := range rows {
		labels[i] = operatorText(row.Label)
	}
	labelWidth := serviceLabelWidth(labels)
	for _, row := range rows {
		port := "Not reported"
		if row.Port != nil {
			port = strconv.Itoa(*row.Port)
		}
		value := operatorText(row.Protocol) + " · " + port
		if availability := opAvailabilityReason(row.Availability); availability != "" {
			value += " · " + availability
		}
		marker := strings.Repeat(" ", 2)
		for _, line := range serviceActionLine(marker, operatorText(row.Label), value, labelWidth, width) {
			lines = append(lines, line)
		}
	}
	return lines
}

func (m operatorModel) serviceDetailEndpointsContent(width int) []string {
	lines := []string{serviceHeading("Endpoints"), ""}
	if m.detail == nil {
		return append(lines, serviceEmptyLines("No endpoints reported.", width)...)
	}
	return append(lines, m.serviceEndpointEntries(m.detail.Endpoints, width)...)
}

func (m operatorModel) serviceLifecycleContent(width int) []string {
	lines := []string{serviceHeading("Actions"), ""}
	rows := []struct{ label, value, marker string }{}
	if m.lifecycle != nil {
		for i, capability := range m.lifecycle.Capabilities {
			value := serviceAvailabilityLabel(capability.Availability)
			rows = append(rows, struct{ label, value, marker string }{operatorLifecycleLabel(capability.ID), value, m.serviceCursor(i)})
		}
		if pinnedClientService(m.service) {
			rows = append(rows, struct{ label, value, marker string }{"Check new releases", "", m.serviceCursor(len(rows))})
		}
	}
	if m.actionsReadWarning != "" {
		rows = append(rows, struct{ label, value, marker string }{"Declared actions", m.actionsReadWarning, strings.Repeat(" ", 2)})
	}
	declaredStart := len(rows)
	if m.actions != nil {
		for _, action := range m.actions.Actions {
			value := strings.TrimSpace(action.Description)
			reason := serviceAvailabilityLabel(action.Availability)
			if value != "" {
				value += " · " + reason
			} else {
				value = reason
			}
			rows = append(rows, struct{ label, value, marker string }{action.ActionID, value, m.serviceCursor(declaredStart)})
			declaredStart++
		}
	}
	if len(rows) == 0 {
		message := "No lifecycle actions declared."
		if m.lifecycle == nil {
			message = "No lifecycle actions reported."
		} else if !m.lifecycle.Availability.Available {
			message = "Lifecycle actions unavailable · " + operatorReason(m.lifecycle.Availability)
		}
		return append(lines, serviceEmptyLines(message, width)...)
	}
	labels := make([]string, len(rows))
	for i, row := range rows {
		labels[i] = row.label
	}
	labelWidth := serviceLabelWidth(labels)
	for _, row := range rows {
		lines = append(lines, serviceActionLine(row.marker, row.label, row.value, labelWidth, width)...)
	}
	return lines
}

func (m operatorModel) serviceSetupContent(width int) []string {
	lines := []string{serviceHeading("Setup"), ""}
	if m.setup == nil {
		return append(lines, serviceEmptyLines("No setup form reported.", width)...)
	}
	if len(m.setup.Steps) == 0 {
		message := "No setup steps declared."
		if !m.setup.Availability.Available {
			message = "Setup unavailable · " + operatorReason(m.setup.Availability)
		}
		return append(lines, serviceEmptyLines(message, width)...)
	}
	labels := make([]string, len(m.setup.Steps))
	for i, step := range m.setup.Steps {
		labels[i] = operatorText(step.StepID)
	}
	labelWidth := serviceLabelWidth(labels)
	for i, step := range m.setup.Steps {
		value := operatorText(step.Description)
		status := "no last run"
		if step.Status != nil {
			status = *step.Status
		}
		reason := serviceAvailabilityLabel(step.Availability)
		if value != "" {
			value += " · " + status + " · " + reason
		} else {
			value = status + " · " + reason
		}
		lines = append(lines, serviceActionLine(m.serviceCursor(i), operatorText(step.StepID), value, labelWidth, width)...)
	}
	return lines
}

func (m operatorModel) serviceUpdatesContent(width int) []string {
	lines := []string{serviceHeading("Updates"), ""}
	if m.updates == nil {
		return append(lines, serviceEmptyLines("No update status reported.", width)...)
	}
	r := m.updates
	install := "Not reported"
	if r.Availability.Available && r.CandidateID != nil && r.ExpectedRevision != nil {
		install = "available"
	} else if !r.Availability.Available {
		install = serviceAvailabilityLabel(r.Availability)
	} else {
		install = "no candidate"
	}
	actions := []struct{ label, value string }{
		{"Check updates", ""},
		{"Download update", ""},
		{"Install update", install},
	}
	labelWidth := serviceLabelWidth([]string{"Check updates", "Download update", "Install update", "Running service"})
	for i, action := range actions {
		lines = append(lines, serviceActionLine(m.serviceCursor(i), action.label, action.value, labelWidth, width)...)
	}
	lines = append(lines, "")
	entries := []serviceKV{
		serviceFactKV("Mode", r.Mode),
		serviceFactKV("Running service", r.RunningService),
		serviceFactKV("Check status", r.CheckStatus),
	}
	if r.CandidateID != nil {
		entries = append(entries, serviceKV{label: "Candidate", value: operatorText(*r.CandidateID)})
	}
	lines = append(lines, serviceKVGrid(entries, width)...)
	return lines
}

func (m operatorModel) serviceRecoveryContent(width int) []string {
	lines := []string{serviceHeading("Recovery"), ""}
	if m.recovery == nil {
		return append(lines, serviceEmptyLines("No recovery records reported.", width)...)
	}
	status := serviceAvailabilityLabel(m.recovery.Doctor.Availability)
	if m.recoveryHistory.Stale {
		status = "refresh required"
	}
	lines = append(lines, serviceActionLine(m.serviceCursor(0), "Run doctor", status, serviceLabelWidth([]string{"Run doctor"}), width)...)
	if m.recoveryHistory.Stale {
		lines = append(lines, serviceDim("Recovery history is stale."))
	}
	if m.recoveryHistory.Truncated {
		lines = append(lines, serviceDim("Core reported a truncated recovery history."))
	}
	if len(m.recoveryHistory.Rows) == 0 {
		lines = append(lines, "")
		lines = append(lines, serviceEmptyLines(servicePageEmpty("recovery records", m.recoveryHistory.Complete, m.recoveryHistory.Truncated), width)...)
		return m.appendServiceSnapshot(lines, width)
	}
	lines = append(lines, "", serviceAccentHeading("History"), "")
	for _, event := range m.recoveryHistory.Rows {
		parts := []string{operatorText(event.Kind), operatorText(event.Status)}
		if event.Phase != nil && *event.Phase != "" {
			parts = append(parts, operatorText(*event.Phase))
		}
		if event.StepCount > 0 {
			parts = append(parts, fmt.Sprintf("%d steps, %d failed", event.StepCount, event.FailedSteps))
		}
		if event.Blocked {
			parts = append(parts, "blocked")
		}
		lines = append(lines, serviceNormal(strings.Join(parts, " · ")))
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceEndpointsContent(width int) []string {
	lines := []string{serviceHeading("Endpoints"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current endpoints observation unavailable.", width)...)
	}
	if len(m.endpoints.Rows) == 0 {
		lines = append(lines, serviceEmptyLines(servicePageEmpty("endpoints", m.endpoints.Complete, m.endpoints.Truncated), width)...)
		return m.appendServiceSnapshot(lines, width)
	}
	lines = append(lines, m.serviceEndpointEntries(m.endpoints.Rows, width)...)
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceVariablesContent(width int) []string {
	lines := []string{serviceHeading("Variables"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current variables observation unavailable.", width)...)
	}
	if len(m.variables.Rows) == 0 {
		lines = append(lines, serviceEmptyLines(servicePageEmpty("variables", m.variables.Complete, m.variables.Truncated), width)...)
		return m.appendServiceSnapshot(lines, width)
	}
	labels := make([]string, len(m.variables.Rows))
	for i, row := range m.variables.Rows {
		labels[i] = operatorText(row.Name)
	}
	labelWidth := serviceLabelWidth(labels)
	for _, row := range m.variables.Rows {
		value := operatorText(strings.TrimSpace(row.Scope)) + " · " + operatorText(strings.TrimSpace(row.Resolution))
		lines = append(lines, serviceActionLine("  ", operatorText(row.Name), value, labelWidth, width)...)
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceHealthContent(width int) []string {
	lines := []string{serviceHeading("Health"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current health observation unavailable.", width)...)
	}
	if len(m.health.Rows) == 0 {
		lines = append(lines, serviceEmptyLines(servicePageEmpty("health records", m.health.Complete, m.health.Truncated), width)...)
		return m.appendServiceSnapshot(lines, width)
	}
	for _, row := range m.health.Rows {
		value := operatorText(strings.TrimSpace(row.Status))
		summary := operatorText(strings.TrimSpace(row.Summary))
		line := value
		if summary != "" {
			if line != "" {
				line += " · "
			}
			line += summary
		}
		lines = append(lines, serviceNormal(line))
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceHistoryContent(width int) []string {
	lines := []string{serviceHeading("History"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current history observation unavailable.", width)...)
	}
	if len(m.history.Rows) == 0 {
		lines = append(lines, serviceEmptyLines(servicePageEmpty("history records", m.history.Complete, m.history.Truncated), width)...)
		return m.appendServiceSnapshot(lines, width)
	}
	for _, row := range m.history.Rows {
		outcome := ""
		if row.Outcome != nil {
			outcome = *row.Outcome
		}
		parts := []string{operatorText(row.Kind), operatorText(row.Status), operatorText(row.Phase)}
		if outcome != "" {
			parts = append(parts, operatorText(outcome))
		}
		if summary := operatorText(strings.TrimSpace(row.Summary)); summary != "" {
			parts = append(parts, summary)
		}
		lines = append(lines, serviceNormal(strings.Join(parts, " · ")))
	}
	return m.appendServiceSnapshot(lines, width)
}

func (m operatorModel) serviceMetadataContent(width int) []string {
	lines := []string{serviceHeading("Metadata"), ""}
	if !m.pageSelectionCurrent() {
		return append(lines, serviceEmptyLines("Current metadata observation unavailable.", width)...)
	}
	if m.formReadFailed() {
		return append(lines, serviceEmptyLines("Metadata read unavailable; current values need refresh.", width)...)
	}
	if m.meta == nil {
		return append(lines, serviceEmptyLines("No metadata reported.", width)...)
	}
	favorite, favoriteDim := "Not reported", true
	if m.meta.Favorite != nil {
		favorite = strconv.FormatBool(*m.meta.Favorite)
		favoriteDim = false
	}
	layout, layoutDim := "Not reported", true
	if !m.meta.Availability.Available {
		layout = "Unavailable"
	} else if m.meta.Position == nil {
		layout = "automatic"
		layoutDim = false
	} else {
		layout = fmt.Sprintf("%d,%d", m.meta.Position.X, m.meta.Position.Y)
		layoutDim = false
	}
	revision, revisionDim := "Not reported", true
	if m.meta.SourceRevision != nil {
		revision = operatorText(*m.meta.SourceRevision)
		revisionDim = false
	}
	labels := []string{"Favorite", "Layout", "Revision"}
	values := []string{favorite, layout, revision}
	dims := []bool{favoriteDim, layoutDim, revisionDim}
	labelWidth := serviceLabelWidth(labels)
	for i := range labels {
		line := strings.Repeat(" ", 2) + serviceDim(padServiceCell(labels[i], labelWidth)) + "  "
		if dims[i] {
			line += serviceDim(values[i])
		} else {
			line += serviceNormal(values[i])
		}
		lines = append(lines, strings.TrimRight(line, " "))
	}
	if !m.meta.Availability.Available {
		lines = append(lines, "")
		lines = append(lines, serviceEmptyLines("Metadata unavailable · "+operatorReason(m.meta.Availability), width)...)
	}
	return lines
}

func serviceAvailabilityLabel(value api.OperatorAvailability) string {
	if value.Available {
		return "available"
	}
	return operatorReason(value)
}

func opAvailabilityReason(value api.OperatorAvailability) string {
	if value.Available {
		return ""
	}
	return operatorReason(value)
}

func (m operatorModel) serviceConfigFallbackContent(width int) []string {
	lines := []string{serviceHeading("Config"), ""}
	if m.config == nil {
		return append(lines, serviceEmptyLines("No configuration reported.", width)...)
	}
	rows := configTreeRows(*m.config, m.stagedConfigOperations())
	if len(rows) == 0 {
		message := "No configuration fields reported."
		if !m.config.Availability.Available {
			message = "Configuration unavailable · " + operatorReason(m.config.Availability)
		}
		return append(lines, serviceEmptyLines(message, width)...)
	}
	labels := make([]string, len(rows))
	values := make([]string, len(rows))
	labelWidth := 0
	for i, row := range rows {
		label := operatorText(row.Label)
		if row.Modified != "" {
			label = row.Modified + " " + label
		}
		labels[i] = label
		labelWidth = max(labelWidth, ansi.StringWidth(label))
		value := strings.TrimSpace(row.Value)
		if value == "" || value == "unknown" {
			value = "Not reported"
		}
		if row.FieldIndex < len(m.config.Fields) {
			field := m.config.Fields[row.FieldIndex]
			if field.Readonly {
				value += " · read-only"
			} else if reason := operatorReason(field.Availability); reason != "available" {
				value += " · " + reason
			}
		}
		values[i] = operatorText(value + " · " + row.Type)
	}
	labelWidth = min(labelWidth, max(12, width-16))
	valueWidth := max(1, width-2-labelWidth-2)
	for i := range rows {
		marker := "  "
		if m.focus == 1 && m.row == i {
			marker = operatorRender(operatorFocusStyle, "> ")
		}
		label := configTableMiddleEllipsize(labels[i], labelWidth)
		value := values[i]
		if ansi.StringWidth(value) > valueWidth {
			value = ansi.Truncate(value, valueWidth, "…")
		}
		line := marker + serviceDim(padServiceCell(label, labelWidth)) + "  " + serviceNormal(value)
		lines = append(lines, strings.TrimRight(line, " "))
	}
	if len(m.stagedConfigOperations()) > 0 {
		lines = append(lines, serviceDim(fmt.Sprintf("%d staged changes · * marks pending edits", len(m.stagedConfigOperations()))))
	}
	return lines
}

func (m operatorModel) serviceBackupsContent(width int) []string {
	lines := []string{serviceHeading("Backups"), ""}
	if m.configTab != 1 {
		return append(lines, serviceEmptyLines("No configuration backups reported.", width)...)
	}
	if m.configHistory.Restore != nil || m.configHistory.Diff != nil {
		return append(lines, serviceEmptyLines("Configuration backups are not shown while a backup review is active.", width)...)
	}
	header := m.configHistoryHeaderRows()
	index := 0
	for _, row := range header {
		marker := "  "
		line := row
		if strings.HasPrefix(row, "Drift checked: ") {
			rest := strings.TrimPrefix(row, "Drift checked: ")
			if at, _, ok := strings.Cut(rest, " · "); ok {
				line = "Drift checked   " + serviceRelativeTime(at, m.observationTime())
				if configured, cut := strings.CutPrefix(rest[len(at)+3:], "configured="); cut {
					line += " · configured=" + configured
				}
			}
		} else if strings.HasPrefix(row, "Current hash: ") {
			line = "Current hash   " + strings.TrimPrefix(row, "Current hash: ")
		} else if strings.HasPrefix(row, "Drift: ") {
			line = "Drift: " + strings.TrimPrefix(row, "Drift: ")
		}
		for _, part := range wrapPlainWords(line, width) {
			if part == line && marker != "  " {
				lines = append(lines, marker+serviceNormal(part))
			} else {
				lines = append(lines, serviceNormal(part))
			}
		}
		index++
	}
	for _, revision := range m.configHistory.Revisions {
		created := serviceRelativeTime(revision.CreatedAt, m.observationTime())
		reason := ""
		if revision.Reason != nil {
			reason = operatorText(*revision.Reason)
		}
		value := created
		if reason != "" {
			value += " · " + reason
		}
		if revision.ValidationStatus != "" {
			value += " · " + operatorText(revision.ValidationStatus)
		}
		marker := "  "
		if m.focus == 1 && m.row == index {
			marker = operatorRender(operatorFocusStyle, "> ")
		}
		lines = append(lines, serviceActionLine(marker, operatorText(revision.RevisionID), value, serviceLabelWidth([]string{revision.RevisionID}), width)...)
		index++
	}
	if m.configHistory.Loaded && len(m.configHistory.Revisions) == 0 {
		lines = append(lines, serviceDim("No configuration backups."))
	}
	if m.configHistory.Next != nil {
		lines = append(lines, "", serviceDim("Partial snapshot · n Load more"))
	}
	return lines
}

func serviceRelativeTime(value string, now time.Time) string {
	if strings.TrimSpace(value) == "" {
		return "Not reported"
	}
	parsed, err := time.Parse(time.RFC3339Nano, value)
	if err != nil {
		return operatorText(value)
	}
	delta := parsed.Sub(now)
	if delta < 0 {
		delta = -delta
		if delta < time.Minute {
			return fmt.Sprintf("%ds ago", int(delta.Seconds()))
		}
		if delta < time.Hour {
			return fmt.Sprintf("%dm ago", int(delta.Minutes()))
		}
		if delta < 24*time.Hour {
			return fmt.Sprintf("%dh %02dm ago", int(delta.Hours()), int(delta.Minutes())%60)
		}
		return fmt.Sprintf("%dd ago", int(delta.Hours())/24)
	}
	if delta < time.Minute {
		return fmt.Sprintf("in %ds", int(delta.Seconds()))
	}
	if delta < time.Hour {
		return fmt.Sprintf("in %dm", int(delta.Minutes()))
	}
	if delta < 24*time.Hour {
		return fmt.Sprintf("in %dh %02dm", int(delta.Hours()), int(delta.Minutes())%60)
	}
	return fmt.Sprintf("in %dd", int(delta.Hours())/24)
}

func (m operatorModel) serviceDeclaredActionsContent(width int) []string {
	lines := []string{serviceHeading("Declared actions"), ""}
	if m.actions == nil {
		return append(lines, serviceEmptyLines("No declared actions reported.", width)...)
	}
	if len(m.actions.Actions) == 0 {
		message := "No declared actions reported."
		if !m.actions.Availability.Available {
			message = "Declared actions unavailable · " + operatorReason(m.actions.Availability)
		}
		return append(lines, serviceEmptyLines(message, width)...)
	}
	labels := make([]string, len(m.actions.Actions))
	for i, action := range m.actions.Actions {
		labels[i] = operatorText(action.ActionID)
	}
	labelWidth := serviceLabelWidth(labels)
	for i, action := range m.actions.Actions {
		value := operatorText(action.Description)
		reason := serviceAvailabilityLabel(action.Availability)
		if value != "" {
			value += " · " + reason
		} else {
			value = reason
		}
		lines = append(lines, serviceActionLine(m.serviceCursor(i), operatorText(action.ActionID), value, labelWidth, width)...)
	}
	return lines
}

func (m operatorModel) serviceL2Lines(width int) ([]string, bool) {
	if m.focus != 1 || m.navigationItem != "" || !m.pageSelectionCurrent() {
		return nil, false
	}
	switch m.journey {
	case "service_access":
		return m.serviceAccessContent(width), true
	case "service_secrets":
		return m.serviceSecretsContent(width), true
	case "detail":
		return m.serviceDetailContent(width), true
	case "lifecycle":
		return m.serviceLifecycleContent(width), true
	case "setup":
		return m.serviceSetupContent(width), true
	case "updates":
		return m.serviceUpdatesContent(width), true
	case "recovery":
		return m.serviceRecoveryContent(width), true
	case "endpoints":
		return m.serviceEndpointsContent(width), true
	case "variables":
		return m.serviceVariablesContent(width), true
	case "health_history":
		return m.serviceHealthContent(width), true
	case "history":
		return m.serviceHistoryContent(width), true
	case "metadata":
		return m.serviceMetadataContent(width), true
	case "declared_actions":
		return m.serviceDeclaredActionsContent(width), true
	case "config":
		if m.configTab == 1 {
			return m.serviceBackupsContent(width), true
		}
		return m.serviceConfigFallbackContent(width), true
	}
	return nil, false
}

func (m operatorModel) serviceReadOnlyScrollable() bool {
	if !m.serviceSectionChrome() || m.focus != 1 || m.navigationItem != "" {
		return false
	}
	switch m.journey {
	case "service_access", "service_secrets", "variables", "endpoints", "health_history", "history", "declared_actions":
		return true
	case "detail":
		return m.detailTab == 0 || m.detailTab == 1 || m.detailTab == 2 || m.detailTab == 3
	}
	return false
}
