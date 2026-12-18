package app

import (
	"fmt"
	"strings"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m operatorModel) useLogsView() bool {
	return m.navigationLevel() == 2 && m.journey == "logs" && m.service != "" && m.focus == 1 && m.width >= operatorStackMinWidth && m.height >= operatorStackMinHeight && m.logSearchDraft == nil && !m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired && m.operation == nil && m.warning == "" && m.custodyWarning == "" && m.terminalRefreshWarning == "" && len(m.fieldErrors) == 0
}

// The log table and preview share the original selected page and row index.
// Escaping precedes every cell operation so log data cannot control the terminal.
func (m operatorModel) operatorLogsView() string {
	width := m.serviceContentWidth()
	contentHeight := m.serviceContentHeight()
	current := m.pageSelectionCurrent() && m.logs.Snapshot != ""
	var rows []api.OperatorLogRow
	if current {
		rows = m.logs.Rows
	}
	status := "Pending · no snapshot loaded for this selection."
	if current {
		status = fmt.Sprintf("%d logs · complete observation", len(rows))
		if !m.logs.Complete {
			status = fmt.Sprintf("%d logs · partial observation · n next page", len(rows))
		}
		if m.logs.Truncated {
			status += " · source truncated"
		}
		if m.logs.Stale || operatorSnapshotExpired(m.logs.Expiry, time.Now()) {
			status = "Stale retained logs · F5/Ctrl+R refresh"
		}
	}
	if m.loading {
		status = "Loading… " + status
	}
	if m.errorText != "" {
		status = "Read failed · " + operatorText(m.errorText)
		if current {
			status += " · retained logs"
		}
	}
	if m.followLogs {
		status += " · following"
	}
	if m.logsNotice != "" {
		status += " · " + operatorText(m.logsNotice)
	}
	statusParts := []string{}
	if filter := strings.TrimSpace(operatorText(m.filter())); filter != "" {
		statusParts = append(statusParts, filter)
	}
	statusParts = append(statusParts, status)
	if m.logSearch != "" {
		statusParts = append(statusParts, "Search "+operatorText(m.logSearch))
	}
	lines := []string{serviceHeading("Logs"), ""}
	for _, part := range wrapServiceStatusParts(statusParts, width) {
		lines = append(lines, serviceDim(part))
	}
	lines = append(lines, "")
	lines = append(lines, serviceAccentHeading("   "+padServiceCell("TIME (UTC)", 12)+" "+padServiceCell("STREAM", 8)+" TEXT"))

	preview := m.serviceLogPreview(rows, width)
	headerLines := len(lines)
	available := max(1, contentHeight-headerLines-len(preview))
	const prefixWidth = 25
	textWidth := max(1, width-prefixWidth)
	rowCost := func(row api.OperatorLogRow) int {
		return len(wrapPlainWords(operatorText(row.Text), textWidth))
	}
	start := min(max(0, m.row), max(0, len(rows)-1))
	used := 0
	if len(rows) > 0 {
		used = rowCost(rows[start])
		for start > 0 {
			cost := rowCost(rows[start-1])
			if used+cost > available {
				break
			}
			start--
			used += cost
		}
	}
	rendered := 0
	for index := start; index < len(rows) && rendered < available; index++ {
		row := rows[index]
		style := operatorBaseStyle
		if index%2 == 1 {
			style = style.Background(operatorStripe)
		}
		marker := "  "
		if index == m.row {
			marker = "> "
			style = operatorFocusStyle
		}
		at := operatorText(row.Time)
		if parsed, err := time.Parse(time.RFC3339Nano, row.Time); err == nil {
			at = parsed.UTC().Format("15:04:05.000")
		}
		prefix := " " + marker + padServiceCell(at, 12) + " " + padServiceCell(operatorText(row.Stream), 8) + " "
		parts := wrapPlainWords(operatorText(row.Text), textWidth)
		for i, part := range parts {
			if rendered >= available {
				break
			}
			line := strings.Repeat(" ", prefixWidth) + part
			if i == 0 {
				line = prefix + part
			}
			lines = append(lines, operatorRender(style, padServiceLine(line, width)))
			rendered++
		}
	}
	if len(rows) == 0 && rendered < available {
		line := " No logs in this observation."
		if !current {
			line = " Waiting for logs for the selected service."
		}
		lines = append(lines, serviceDim(padServiceLine(line, width)))
	}
	for _, line := range preview {
		lines = append(lines, line)
	}
	return m.renderServiceContent(lines)
}

func (m operatorModel) serviceLogPreview(rows []api.OperatorLogRow, width int) []string {
	lines := []string{serviceAccentHeading(" Selected log")}
	if m.row < 0 || m.row >= len(rows) {
		return append(lines, serviceDim(" Select a log row to inspect its timestamp and text."))
	}
	row := rows[m.row]
	lines[0] = serviceAccentHeading(fmt.Sprintf(" Selected log · %d of %d", m.row+1, len(rows)))
	timeValue := operatorText(row.Time)
	streamValue := operatorText(row.Stream)
	if row.Truncated {
		streamValue += " · source truncated"
	}
	labelWidth := 8
	valueWidth := max(1, width-labelWidth-3)
	entries := []serviceKV{{label: "Time", value: timeValue}, {label: "Stream", value: streamValue}, {label: "Text", value: operatorText(row.Text)}}
	for _, entry := range entries {
		values := wrapPlainWords(entry.value, valueWidth)
		if len(values) > 4 {
			values = values[:4]
		}
		for i, value := range values {
			label := ""
			if i == 0 {
				label = entry.label
			}
			line := " " + operatorRender(operatorBaseStyle.Foreground(operatorMuted), padServiceCell(label, labelWidth)) + "  " + serviceNormal(value)
			lines = append(lines, strings.TrimRight(line, " "))
		}
	}
	return lines
}

// wrapServiceStatusParts keeps each semantic status phrase whole while packing
// phrases onto lines separated by the shared status separator.
func wrapServiceStatusParts(parts []string, width int) []string {
	width = max(1, width)
	lines := []string{}
	line := ""
	flush := func() {
		if line != "" {
			lines = append(lines, line)
			line = ""
		}
	}
	for _, raw := range parts {
		part := strings.TrimSpace(raw)
		if part == "" {
			continue
		}
		if line != "" && ansi.StringWidth(line+" · "+part) <= width {
			line += " · " + part
			continue
		}
		flush()
		if ansi.StringWidth(part) <= width {
			line = part
			continue
		}
		wrapped := wrapPlainWords(part, width)
		if len(wrapped) > 0 {
			lines = append(lines, wrapped[:len(wrapped)-1]...)
			line = wrapped[len(wrapped)-1]
		}
	}
	flush()
	if len(lines) == 0 {
		return []string{""}
	}
	return lines
}
