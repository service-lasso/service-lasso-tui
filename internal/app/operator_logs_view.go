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
	gutter := 1
	if m.width >= 110 {
		gutter = 2
	}
	width := m.width - 2*gutter
	current := m.pageSelectionCurrent() && m.logs.Snapshot != ""
	var rows []api.OperatorLogRow
	if current {
		rows = m.logs.Rows
	}
	query := "none"
	if m.logSearch != "" {
		query = operatorText(m.logSearch)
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
	lines := []string{
		m.operatorConnectionHeader(width),

		operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" Stream "+operatorText(m.filter())+" · Search "+query, width)),
		operatorRender(operatorBaseStyle.Foreground(operatorMuted), padLine(" "+status, width)),
		operatorRender(operatorBandStyle.Bold(true), padLine("   "+padLine("TIME (UTC)", 12)+" "+padLine("STREAM", 8)+" TEXT", width)),
	}
	if m.serviceSectionChrome() && m.width >= 80 && m.height >= 24 {
		lines = append(append([]string{lines[0]}, m.styledServiceChrome(width)...), lines[1:]...)
	} else {
		lines = append([]string{lines[0], operatorRender(operatorBandStyle.Bold(true), padLine(m.navigationBreadcrumb(), width)), m.operatorTabs(width)}, lines[1:]...)
	}

	footers := m.footerLines(width)
	visible := m.height - len(lines) - 4 - len(footers)
	start := operatorVisibleStart(m.row, len(rows), visible)
	textWidth := width - 25
	for offset := 0; offset < visible; offset++ {
		index := start + offset
		text := ""
		style := operatorBaseStyle
		if offset%2 == 1 {
			style = style.Background(operatorStripe)
		}
		if index < len(rows) {
			row := rows[index]
			marker := "  "
			if index == m.row {
				marker = "> "
				style = operatorFocusStyle
			}
			at := operatorText(row.Time)
			if parsed, err := time.Parse(time.RFC3339Nano, row.Time); err == nil {
				at = parsed.UTC().Format("15:04:05.000")
			}
			text = " " + marker + padLine(at, 12) + " " + padLine(operatorText(row.Stream), 8) + " " + padLine(operatorText(row.Text), textWidth)
		} else if offset == 0 {
			text = " No logs in this observation."
			if !current {
				text = " Waiting for logs for the selected service."
			}
		}
		lines = append(lines, operatorRender(style, padLine(text, width)))
	}
	preview := []string{" Selected log", " Select a log row to inspect its timestamp and text.", "", ""}
	if m.row >= 0 && m.row < len(rows) {
		row := rows[m.row]
		preview[0] = fmt.Sprintf(" Selected log · %d of %d", m.row+1, len(rows))
		preview[1] = " " + operatorText(row.Time) + " · " + operatorText(row.Stream)
		if row.Truncated {
			preview[1] += " · source truncated"
		}
		text := operatorText(row.Text)
		preview[2] = " " + ansi.Cut(text, 0, width-1)
		preview[3] = " " + ansi.Cut(text, width-1, 2*(width-1))
		if ansi.StringWidth(text) > 2*(width-1) {
			preview[3] = " " + ansi.Truncate(ansi.Cut(text, width-1, ansi.StringWidth(text)), width-1, "…")
		}
	}
	for index, line := range preview {
		style := operatorBaseStyle
		if index == 0 {
			style = operatorBandStyle.Bold(true)
		}
		lines = append(lines, operatorRender(style, padLine(line, width)))
	}
	for _, footer := range footers {
		lines = append(lines, padLine(footer, width))
	}
	for index, line := range lines {
		lines[index] = operatorRender(operatorCanvasStyle, strings.Repeat(" ", gutter)) + line + operatorRender(operatorCanvasStyle, strings.Repeat(" ", gutter))
	}
	if m.serviceSectionChrome() && m.width >= 80 && m.height >= 24 {
		return m.composeReadScreen(lines, len(m.serviceSectionRows(width)), len(footers))
	}
	return m.composeReadScreen(lines, 1, len(footers))
}
