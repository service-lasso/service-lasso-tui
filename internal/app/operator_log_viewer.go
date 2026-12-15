package app

import (
	"fmt"
	"io"
	"os"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type operatorLogMatchEntry struct {
	Text  string
	Count int
}
type operatorLogMatchCache struct {
	Scope       operatorPageSelection
	Query       string
	Version     uint64
	Valid       bool
	Count       int
	RowsMatched int
	Rows        map[string]operatorLogMatchEntry
}
type operatorLogViewer struct {
	Version                 uint64
	Matches                 operatorLogMatchCache
	FollowScope             operatorPageSelection
	FollowSet               bool
	Active, Wrap, HideTime  bool
	Query                   string
	QueryScope              operatorPageSelection
	QueryScoped             bool
	MatchRowID              string
	MatchByte               int
	Search                  *operatorDraft
	OriginRow, OriginScroll int
	OriginID                string
	OriginScope             operatorPageSelection
	Tail                    operatorLogBuffer
}

func (m operatorModel) logViewerRows() []api.OperatorLogRow {
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() {
		return nil
	}
	if len(m.logs.seenCursors) > 0 {
		return m.logs.Rows
	}
	if m.logViewer.Tail.Scope == m.pageSelection() && len(m.logViewer.Tail.Rows) > 0 {
		return m.logViewer.Tail.Rows
	}
	return m.logs.Rows
}
func (m *operatorModel) enterLogViewer() tea.Cmd {
	if m.journey != "logs" || !m.pageSelectionCurrent() {
		return nil
	}
	m.logViewer.Active = true
	m.refreshLogMatches()
	m.logViewer.OriginRow, m.logViewer.OriginScroll = m.row, m.scroll
	m.logViewer.OriginScope = m.pageSelection()
	rows := m.logViewerRows()
	if m.row >= 0 && m.row < len(rows) {
		m.logViewer.OriginID = rows[m.row].RowID
	}
	return nil
}
func (m *operatorModel) logViewerMatch(forward bool) {
	rows := m.logViewerRows()
	if len(rows) == 0 || m.logViewer.Query == "" {
		return
	}
	step := 1
	if !forward {
		step = -1
	}
	for offset := 0; offset <= len(rows); offset++ {
		i := (m.row + step*offset) % len(rows)
		if i < 0 {
			i += len(rows)
		}
		spans := ui.FuzzyMatchBounds(operatorText(rows[i].Text), operatorText(m.logViewer.Query))
		if !forward {
			for left, right := 0, len(spans)-1; left < right; left, right = left+1, right-1 {
				spans[left], spans[right] = spans[right], spans[left]
			}
		}
		for _, span := range spans {
			if offset == 0 && rows[i].RowID == m.logViewer.MatchRowID && (forward && span[0] <= m.logViewer.MatchByte || !forward && span[0] >= m.logViewer.MatchByte) {
				continue
			}
			m.stopLogFollow()
			m.row = i
			m.logViewer.MatchRowID, m.logViewer.MatchByte = rows[i].RowID, span[0]
			return
		}
	}
}

func (m *operatorModel) logViewerKey(msg tea.KeyMsg) tea.Cmd {
	v := &m.logViewer
	if editor := v.Search; editor != nil {
		switch msg.String() {
		case "esc":
			m.leaveLogViewer()
		case "enter":
			v.Query = editor.Text
			v.MatchRowID = ""
			v.MatchByte = -1
			v.Search = nil
			m.refreshLogMatches()
			m.logViewerMatch(true)
		case "left":
			editor.moveCursor(false)
		case "right":
			editor.moveCursor(true)
		case "home":
			editor.lineBoundary(false)
		case "end":
			editor.lineBoundary(true)
		case "backspace":
			editor.erase(true)
		case "delete":
			editor.erase(false)
		case "ctrl+u":
			editor.Text = ""
			editor.Cursor = 0
		default:
			if msg.Type == tea.KeyRunes && !msg.Alt {
				editor.insert(string(msg.Runes), 256)
			} else if msg.Type == tea.KeySpace && !msg.Alt {
				editor.insert(" ", 256)
			}
		}
		return nil
	}
	switch msg.String() {
	case "esc":
		m.leaveLogViewer()
	case "f":
		return m.toggleLogFollow()
	case "/":
		v.Search = &operatorDraft{Text: v.Query, Cursor: len(v.Query)}
	case "n":
		m.logViewerMatch(true)
	case "N":
		m.logViewerMatch(false)
	case "w":
		v.Wrap = !v.Wrap
	case "T":
		v.HideTime = !v.HideTime
	case "g":
		m.stopLogFollow()
		m.row, m.scroll = 0, 0
	case "G":
		m.row = max(0, len(m.logViewerRows())-1)
		if !m.followLogs {
			return m.toggleLogFollow()
		}
	case "s":
		filters := make(map[string]string, len(m.filters)+1)
		for key, value := range m.filters {
			filters[key] = value
		}
		m.filters = filters
		streams := []string{"combined", "stdout", "stderr"}
		for i, stream := range streams {
			if stream == m.filter() {
				m.filters["logs"] = streams[(i+1)%len(streams)]
				break
			}
		}
		m.logViewer.Tail = operatorLogBuffer{}
		m.invalidate()
		m.logViewer.Active = true
		return m.load(nil)
	case "up", "k":
		m.stopLogFollow()
		m.row = max(0, m.row-1)
	case "down", "j":
		m.stopLogFollow()
		m.row = min(max(0, len(m.logViewerRows())-1), m.row+1)
	case "pgup":
		m.stopLogFollow()
		m.row = max(0, m.row-max(1, m.height-10))
	case "pgdown":
		m.stopLogFollow()
		m.row = min(max(0, len(m.logViewerRows())-1), m.row+max(1, m.height-10))
	case "y":
		if os.Getenv("TERM") == "dumb" {
			m.logsNotice = "Clipboard unavailable for this terminal"
			return nil
		}
		rows := m.logViewerRows()
		if m.row >= 0 && m.row < len(rows) && !m.logs.Stale && !m.pageSelectionExpired(m.observationTime()) {
			ticket := m.ticket()
			return tea.Exec(&operatorClipboardWrite{Text: operatorText(rows[m.row].Text)}, func(err error) tea.Msg { return operatorLogCopyResult{Ticket: ticket, Err: err} })
		}
	}
	return nil
}

type operatorClipboardWrite struct {
	Text string `json:"-"`
	out  io.Writer
}

func (c *operatorClipboardWrite) SetStdin(io.Reader)    {}
func (c *operatorClipboardWrite) SetStderr(io.Writer)   {}
func (c *operatorClipboardWrite) SetStdout(w io.Writer) { c.out = w }
func (c *operatorClipboardWrite) Run() error {
	if c.out == nil {
		return fmt.Errorf("clipboard output unavailable")
	}
	_, err := io.WriteString(c.out, ansi.SetSystemClipboard(c.Text))
	return err
}
func (m operatorModel) logViewerStatus() string {
	rows := m.logViewerRows()
	matches := 0
	matchedRows := 0
	cache := m.logViewer.Matches
	if cache.Valid && cache.Scope == m.pageSelection() && cache.Query == m.logViewer.Query && cache.Version == m.logViewer.Version && len(rows) > 0 {
		matches = cache.Count
		matchedRows = cache.RowsMatched
	}
	state := "paused"
	if m.followLogs {
		state = "follow 1s"
	}
	status := fmt.Sprintf("%d rows · %s · stream %s", len(rows), state, operatorText(m.filter()))
	if m.logViewer.Query != "" {
		label := "matches"
		if matches == 1 {
			label = "match"
		}
		status += fmt.Sprintf(" · %d %s · %d/%d rows · / %s", matches, label, matchedRows, len(rows), operatorText(m.logViewer.Query))
	}

	return status
}

func (m operatorModel) operatorLogViewerView() string {
	width := max(1, m.width-4)
	context, global := m.overlayFooterParts()
	screen := ui.Screen{Header: m.operatorConnectionHeader(width), Breadcrumb: m.navigationBreadcrumb(), ContextFooter: context, GlobalFooter: global}
	if !m.logViewer.Active {
		screen.Tabs = m.serviceSectionRows(width)
	}
	if m.observationDisplayBlocked() {
		body := []string{"Logs unavailable · current read authorization required"}
		if m.errorText != "" {
			body = append(body, "Read failed · "+operatorText(m.errorText))
		}
		if editor := m.logViewer.Search; editor != nil {
			copy := m
			copy.draft = *editor
			copy.draft.Selector = "Find in logs"
			body = append(body, copy.editorLine())
		}
		screen.Body = body
		return m.renderScreen(screen)
	}
	retained := m.observationRetained(m.observationTime())
	body := m.serviceHeader(width)
	if retained && m.logViewer.Active {
		theme := operatorUITheme()
		for i, line := range body {
			body[i] = theme.Paint(ansi.Strip(line), theme.Muted, theme.Bg)
		}
	}
	pinned := []int{}
	addNotice := func(line string) {
		for _, part := range strings.Split(ansi.Wordwrap(operatorText(line), width, ""), "\n") {
			pinned = append(pinned, len(body))
			body = append(body, part)
		}
	}
	if editor := m.logViewer.Search; editor != nil {
		copy := m
		copy.draft = *editor
		copy.draft.Selector = "Find in logs"
		pinned = append(pinned, len(body))
		body = append(body, copy.editorLine())
	}
	if m.custodyWarning != "" {
		addNotice("Storage custody: " + m.custodyWarning)
	}
	if m.warning != "" {
		addNotice("Retained warning: " + m.warning)
	}
	if m.terminalRefreshWarning != "" {
		addNotice("Original service refresh failed: " + m.terminalRefreshWarning + "; use read refresh to retry.")
	}
	for _, fieldError := range m.fieldErrors {
		addNotice(fieldError.Selector + ": " + api.OperatorMessage(fieldError.Code))
	}
	body = append(body, m.logViewerStatus())
	if m.logSearch != "" {
		body = append(body, "Source search "+operatorText(m.logSearch))
	}
	if m.logViewer.Tail.Gap && len(m.logs.seenCursors) == 0 {
		body = append(body, "Gap: continuity unavailable; showing the newest segment.")
	}
	if m.logsNotice != "" {
		body = append(body, operatorText(m.logsNotice))
	}
	if m.operation != nil {
		op := m.operation.Operation
		for _, line := range []string{"Operation " + op.OperationID, op.ActionID + " " + op.Status + "/" + op.Phase, "Targets: " + strings.Join(op.Targets, ", ")} {
			addNotice(line)
		}
		if m.operation.Result != nil {
			addNotice(m.operation.Result.Summary)
		}
	}
	if m.logs.Stale {
		body = append(body, "Stale retained logs · waiting for a current read")
	} else if retained {
		body = append(body, "Retained admitted logs · last observed read")
	}
	if m.errorText != "" {
		body = append(body, "Read failed · "+operatorText(m.errorText))
	}
	rows := m.logViewerRows()
	if m.logs.Truncated {
		body = append(body, "Core returned a truncated log window.")
	}
	if m.row >= 0 && m.row < len(rows) && rows[m.row].Truncated {
		body = append(body, "Selected log text was truncated by Core.")
	}
	height := max(1, m.height-2-len(screen.Tabs)-len(context)-len(global)-len(body)-2)
	start := max(0, min(m.row, len(rows)-1)-height+1)
	if m.logViewer.Wrap {
		start = max(0, min(m.row, len(rows)-1))
		room := height
		if len(rows) > 0 {
			room -= logViewerRowHeight(rows[start], width, m.logViewer.HideTime)
		}
		for start > 0 && room > 0 {
			cost := logViewerRowHeight(rows[start-1], width, m.logViewer.HideTime)
			if cost > room {
				break
			}
			start--
			room -= cost
		}
	}
	end := min(len(rows), start+height)
	projected := make([]ui.LogLine, 0, max(0, end-start))
	remaining := height
	for _, row := range rows[start:end] {
		at, stream, text := operatorText(row.Time), operatorText(row.Stream), operatorText(row.Text)
		projected = append(projected, ui.LogLine{Time: at, Stream: stream, Text: text})
		cost := 1
		if m.logViewer.Wrap {
			prefixWidth := 3 + ansi.StringWidth(stream)
			if !m.logViewer.HideTime {
				prefixWidth += ansi.StringWidth(at) + 1
			}
			cost = max(1, (ansi.StringWidth(text)+max(1, width-prefixWidth)-1)/max(1, width-prefixWidth))
		}
		remaining -= cost
		if remaining <= 0 {
			break
		}
	}
	if len(rows) == 0 {
		message := "No logs yet for this service."
		if m.logViewer.Active {
			message = "No logs yet. Esc returns to service controls."
		} else if m.bindingAllowed("S") {
			message = "No logs yet. S opens the Start review."
		}
		body = append(body, message)
	} else {
		body = append(body, (ui.LogView{Fuzzy: true, Rows: projected, Selected: m.row - start, Width: width, Height: height, Query: operatorText(m.logViewer.Query), FocusMatch: m.row >= 0 && m.row < len(rows) && rows[m.row].RowID == m.logViewer.MatchRowID, MatchByte: m.logViewer.MatchByte, Wrap: m.logViewer.Wrap, Timestamps: !m.logViewer.HideTime, Retained: retained, Theme: operatorUITheme()}).Render()...)
	}
	budget := max(1, m.height-2-len(screen.Tabs)-len(context)-len(global)-2)
	screen.Body = operatorViewport(body, budget, len(body)-1, pinned)
	return m.renderScreen(screen)
}

func (m *operatorModel) initializeLogFollow() tea.Cmd {
	if m.journey != "logs" || !m.pageSelectionCurrent() || m.logs.Stale || m.logFollowHidden() {
		return nil
	}
	scope := m.pageSelection()
	if m.logViewer.FollowSet && m.logViewer.FollowScope == scope {
		return nil
	}
	m.logViewer.FollowSet = true
	m.logViewer.FollowScope = scope
	if m.followLogs {
		return m.nextLogFollowTick()
	}
	return m.toggleLogFollow()
}

func (m operatorModel) useFocusedLogView() bool {
	return (m.navigationLevel() == 2 || m.logViewer.Active) && m.journey == "logs" && m.service != "" && m.focus == 1 && m.width >= 60 && m.height >= 18 && m.logSearchDraft == nil && (!m.draft.Dirty && m.draft.Preview == nil || m.draft.Sent || m.draft.Retired) && (m.logViewer.Active || m.logViewer.FollowSet && m.logViewer.FollowScope == m.pageSelection() || m.logViewer.Tail.Scope == m.pageSelection() && len(m.logViewer.Tail.Rows) > 0)
}

type operatorLogCopyResult struct {
	Ticket operatorTicket `json:"-"`
	Err    error          `json:"-"`
}

func (m *operatorModel) leaveLogViewer() {
	m.logViewer.Active = false
	m.logViewer.Search = nil
	if m.logViewer.OriginScope == m.pageSelection() {
		m.row, m.scroll = m.logViewer.OriginRow, m.logViewer.OriginScroll
		for i, row := range m.logViewerRows() {
			if row.RowID == m.logViewer.OriginID {
				m.row = i
				break
			}
		}
	}
	m.clampJourneyPosition()
	m.navigationTaskOpen = false
	m.navigationTaskOrigin = nil
}
func (m operatorModel) logFollowHidden() bool {
	if m.logViewer.Search != nil || m.observationOverlay() {
		return true
	}
	if !m.logViewer.Active {
		return m.navigationTask() || m.navigationTaskOpen
	}
	visible := m
	visible.logViewer.Active = false
	visible.navigationTaskOpen = false
	return visible.navigationTask()
}

// Counts are reducer-owned and scoped to the exact admitted row set and query.
// Frames use the cached aggregate; unchanged Core IDs/text reuse their counts.
func (m *operatorModel) refreshLogMatches() {
	m.retireForeignLogQuery()
	if m.journey != "logs" || !m.pageSelectionCurrent() {
		return
	}
	scope := m.pageSelection()
	prior := m.logViewer.Matches
	query, version := m.logViewer.Query, m.logViewer.Version
	if prior.Valid && prior.Scope == scope && prior.Query == query && prior.Version == version {
		return
	}
	next := operatorLogMatchCache{Scope: scope, Query: query, Version: version, Valid: true}
	if query != "" {
		rows := m.logViewerRows()
		next.Rows = make(map[string]operatorLogMatchEntry, len(rows))
		for _, row := range rows {
			entry, ok := prior.Rows[row.RowID]
			if !ok || prior.Scope != scope || prior.Query != query || entry.Text != row.Text {
				entry = operatorLogMatchEntry{Text: row.Text, Count: ui.FuzzyCount(operatorText(row.Text), operatorText(query))}
			}
			next.Rows[row.RowID] = entry
			next.Count += entry.Count
			if entry.Count > 0 {
				next.RowsMatched++
			}
		}
	}
	m.logViewer.Matches = next
}

func (m operatorModel) logViewerEnterAvailable() bool {
	return m.journey == "logs" && m.focus == 1 && !m.loading && m.pageSelectionCurrent() && !m.observationDisplayBlocked()
}
func (m operatorModel) logCopyAvailable() bool {
	rows := m.logViewerRows()
	return os.Getenv("TERM") != "dumb" && m.row >= 0 && m.row < len(rows) && !m.logs.Stale && !m.pageSelectionExpired(m.observationTime())
}

func (m operatorModel) logViewerSearchLine() string {
	copy := m
	copy.draft = *m.logViewer.Search
	copy.draft.Selector = "Find in logs"
	return copy.editorLine()
}

// This scans at most the physical viewport's preceding rows, never the whole ring.
func logViewerRowHeight(row api.OperatorLogRow, width int, hideTime bool) int {
	prefix := 3 + ansi.StringWidth(operatorText(row.Stream))
	if !hideTime {
		prefix += ansi.StringWidth(operatorText(row.Time)) + 1
	}
	room := max(1, width-prefix)
	return max(1, (ansi.StringWidth(operatorText(row.Text))+room-1)/room)
}

func (m *operatorModel) retireForeignLogQuery() {
	scope := m.pageSelection()
	if m.logViewer.QueryScoped && m.logViewer.QueryScope != scope {
		m.logViewer.Query = ""
		m.logViewer.MatchRowID = ""
		m.logViewer.MatchByte = 0
		m.logViewer.Matches = operatorLogMatchCache{}
	}
	m.logViewer.QueryScope, m.logViewer.QueryScoped = scope, true
}
