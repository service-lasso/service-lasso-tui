package app

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
	"github.com/muesli/termenv"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func logViewerRune(s string) tea.KeyMsg { return tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(s)} }
func TestLogViewerControlsAndLiteralSearch(t *testing.T) {
	m := logsViewTestModel()
	m.row, m.scroll = 4, 2
	m.enterLogViewer()
	m.logViewerKey(logViewerRune("w"))
	m.logViewerKey(logViewerRune("T"))
	if !m.logViewer.Wrap || !m.logViewer.HideTime {
		t.Fatal("toggles ignored")
	}
	m.logViewerKey(logViewerRune("/"))
	m.logViewerKey(logViewerRune("q?:"))
	if m.logViewer.Search.Text != "q?:" {
		t.Fatal("search consumed globals")
	}
	m.logViewerKey(tea.KeyMsg{Type: tea.KeyEsc})
	if m.logViewer.Active || m.logViewer.Search != nil || m.row != 4 || m.scroll != 2 {
		t.Fatal("search Escape did not restore L2")
	}
	m.enterLogViewer()
	m.logViewer.Query = "row 10"
	m.logViewerMatch(true)
	if m.row != 10 {
		t.Fatal("next match", m.row)
	}
	m.logViewerKey(tea.KeyMsg{Type: tea.KeyEsc})
	if m.logViewer.Active || m.row != 4 || m.scroll != 2 {
		t.Fatal("viewer failed exact L2 restoration")
	}
}
func TestLogViewerTopTailAndForeignRows(t *testing.T) {
	m := logsViewTestModel()
	m.enterLogViewer()
	m.logViewerKey(logViewerRune("g"))
	if m.row != 0 || m.followLogs {
		t.Fatal("top did not pause")
	}
	m.logViewerKey(logViewerRune("G"))
	if !m.followLogs || m.row != len(m.logs.Rows)-1 {
		t.Fatal("tail did not resume")
	}
	m.service = "foreign"
	if len(m.logViewerRows()) != 0 {
		t.Fatal("foreign rows became copyable")
	}
}
func TestClipboardWritesOnlyEncodedSanitizedLine(t *testing.T) {
	var out bytes.Buffer
	command := operatorClipboardWrite{Text: operatorText("literal\x1b[31m\nmessage")}
	command.SetStdout(&out)
	if err := command.Run(); err != nil {
		t.Fatal(err)
	}
	text := out.String()
	encoded := strings.TrimSuffix(strings.TrimPrefix(text, "\x1b]52;c;"), "\a")
	decoded, err := base64.StdEncoding.DecodeString(encoded)
	if err != nil || string(decoded) != command.Text || bytes.Contains(decoded, []byte{27}) {
		t.Fatal("unsafe clipboard output", out.String())
	}
	m := logsViewTestModel()
	m.logs.Rows = []api.OperatorLogRow{{Text: "permitted"}}
	m.logs.Stale = true
	if cmd := m.logViewerKey(logViewerRune("y")); cmd != nil {
		t.Fatal("stale line copied")
	}
}

func BenchmarkOperatorLogViewer10000(b *testing.B) {
	for _, test := range []struct {
		name, text, query string
		wrap              bool
	}{
		{"normal", "WARN repeated request with a long display message", "WARN", false},
		{"long-wrapped", strings.Repeat("WARN ", 819), "WARN", true},
		{"single-character-max", strings.Repeat("a", 4096), "a", true},
	} {
		b.Run(test.name, func(b *testing.B) {
			b.Setenv("NO_COLOR", "")
			m := logsViewTestModel()
			m.width, m.height = 120, 36
			m.logViewer.Active = true
			m.logViewer.Query = test.query
			m.logViewer.Wrap = test.wrap
			m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(0, 10000)}
			for i := range m.logViewer.Tail.Rows {
				m.logViewer.Tail.Rows[i].Text = test.text
				m.logViewer.Tail.Rows[i].Time = "2026-12-15T02:00:00.000Z"
				m.logViewer.Tail.Rows[i].Stream = "stderr"
			}
			m.row = 9999
			m.refreshLogMatches()
			previous, profile := tuiColorForced, lipgloss.ColorProfile()
			enabled := true
			tuiColorForced = &enabled
			lipgloss.SetColorProfile(termenv.TrueColor)
			b.Cleanup(func() { tuiColorForced = previous; lipgloss.SetColorProfile(profile) })
			b.ResetTimer()
			for i := 0; i < b.N; i++ {
				m.View()
			}
		})
	}
}

func TestLogViewerRetainsOperationAndL3EmptyHint(t *testing.T) {
	m := logsViewTestModel()
	m.enterLogViewer()
	m.draft = operatorDraft{Dirty: true, Sent: true}
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "retained-operation", ActionID: "service_start", Status: "succeeded", Phase: "settled", Targets: []string{m.service}}}
	if !m.useFocusedLogView() {
		t.Fatal("retained custody disabled log viewer")
	}
	view := m.operatorLogViewerView()
	for _, text := range []string{"retained-operation", "service_start succeeded/settled", "Targets: echo-service"} {
		if !strings.Contains(view, text) {
			t.Fatal("hidden operation", view)
		}
	}
	m.operation = nil
	m.draft = operatorDraft{}
	m.logs.Rows = nil
	m.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: m.service, Running: "no"}}
	view = m.operatorLogViewerView()
	if strings.Contains(view, "press S") || !strings.Contains(view, "Esc returns to service controls") {
		t.Fatal("unhandled action advertised", view)
	}
}

func TestLogViewerHistoricalPagesStayVisibleOutsideTail(t *testing.T) {
	m := logsViewTestModel()
	m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(100, 150)}
	m.logs.seenCursors = map[string]bool{"older-page": true}
	m.logs.Rows = logBufferRows(0, 100)
	m.row = 40
	if rows := m.logViewerRows(); len(rows) != 100 || rows[0].RowID != "0" || rows[m.row].RowID != "40" {
		t.Fatal("tail hid admitted historical rows")
	}
	if len(m.logViewer.Tail.Rows) != 50 || m.logViewer.Tail.Rows[0].RowID != "100" {
		t.Fatal("history changed tail")
	}
}

func TestLogViewerHistoricalReceiptDoesNotRestartFollowOrHidePage(t *testing.T) {
	m := logsViewTestModel()
	m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(100, 150)}
	cursor := "older"
	m.logs.Next = &cursor
	m.logs.Complete = false
	page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: m.logs.Snapshot, SourceRevision: m.logs.Revision, ExpiresAt: m.logs.Expiry, Rows: []api.OperatorLogRow{{RowID: "historical", Text: "historical admitted line"}}}
	updated, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Cursor: &cursor, Data: page})
	m = updated.(operatorModel)
	rows := m.logViewerRows()
	if len(rows) != 31 || rows[len(rows)-1].RowID != "historical" || m.followLogs || m.logViewer.Tail.Rows[0].RowID != "100" {
		t.Fatal("history receipt changed tail or became hidden")
	}
	m.row = len(rows) - 1
	if !strings.Contains(m.operatorLogViewerView(), "historical admitted line") {
		t.Fatal("new admitted page absent from normal view")
	}
}

func TestLogViewerEscapeRestoresIdentityAfterTailTrim(t *testing.T) {
	m := logsViewTestModel()
	m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(0, 10000)}
	m.row = 100
	m.enterLogViewer()
	m.logViewer.Tail.merge(m.pageSelection(), logBufferRows(9999, 10025))
	m.row = 9999
	m.leaveLogViewer()
	if m.logViewerRows()[m.row].RowID != "100" {
		t.Fatal("trim retargeted Escape row")
	}
}

func TestLogViewerPausedHeaderDoesNotAdvertiseAReadTimer(t *testing.T) {
	m := logsFollowTestModel()
	m.enterLogViewer()
	now := m.observationTime()
	m.setObservation(m.observationScope(), observationPoll{Observed: now})
	if status := m.observationStatus(now); status != "paused · read 0s" {
		t.Fatal(status)
	}
	m.invalidate()
	if m.logViewer.Active || m.logViewer.Search != nil {
		t.Fatal("navigation retained editor ownership")
	}
}

func TestLogViewerDumbTerminalRefusesClipboard(t *testing.T) {
	t.Setenv("TERM", "dumb")
	m := logsViewTestModel()
	if command := m.logViewerKey(logViewerRune("y")); command != nil || !strings.Contains(m.logsNotice, "Clipboard unavailable") {
		t.Fatal("dumb terminal emitted OSC52")
	}
}

func TestLogClipboardResultKeepsFailurePrivate(t *testing.T) {
	message := operatorLogCopyResult{Err: errors.New("private-original-error")}
	encoded, err := json.Marshal(message)
	if err != nil || string(encoded) != "{}" {
		t.Fatal("clipboard result exposed original error")
	}
}

func TestLogViewerInitialEmptyReadUsesUsefulNormalView(t *testing.T) {
	m := logsFollowTestModel()
	m.logs.Rows = nil
	m.initializeLogFollow()
	if !m.useFocusedLogView() || !strings.Contains(m.View(), "No logs yet") {
		t.Fatal("empty current log read used legacy empty table")
	}
}

func TestLogViewerNavigatesIndividualOccurrences(t *testing.T) {
	m := logsViewTestModel()
	m.logs.Rows = []api.OperatorLogRow{{RowID: "one", Text: "match and match"}, {RowID: "two", Text: "match"}}
	m.row = 0
	m.logViewer.Query = "match"
	m.logViewerMatch(true)
	if m.row != 0 || m.logViewer.MatchByte != 0 {
		t.Fatal("first occurrence skipped")
	}
	m.logViewerMatch(true)
	if m.row != 0 || m.logViewer.MatchByte != 10 {
		t.Fatal("same-row occurrence skipped")
	}
	m.logViewerMatch(true)
	if m.row != 1 || m.logViewer.MatchByte != 0 {
		t.Fatal("next row occurrence skipped")
	}
	m.logViewerMatch(false)
	if m.row != 0 || m.logViewer.MatchByte != 10 {
		t.Fatal("previous occurrence wrong")
	}
}

func TestLogViewerMatchCacheIsBoundedByRowsAndExactText(t *testing.T) {
	m := logsViewTestModel()
	m.logViewer.Query = "a"
	m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(0, 10000)}
	for i := range m.logViewer.Tail.Rows {
		m.logViewer.Tail.Rows[i].Text = strings.Repeat("a", 4096)
	}
	m.logViewer.Version++
	m.refreshLogMatches()
	if m.logViewer.Matches.Count != 40960000 || len(m.logViewer.Matches.Rows) != 10000 {
		t.Fatal("match cache used occurrence-sized state")
	}
	m.logViewer.Tail.Rows = m.logViewer.Tail.Rows[9000:]
	m.logViewer.Version++
	m.refreshLogMatches()
	if len(m.logViewer.Matches.Rows) != 1000 || m.logViewer.Matches.Count != 4096000 {
		t.Fatal("cache retained retired rows")
	}
	m.logViewer.Tail.Rows[0].Text = "aaa"
	m.logViewer.Version++
	m.refreshLogMatches()
	if m.logViewer.Matches.Count != 4091907 {
		t.Fatal("cache reused changed text", m.logViewer.Matches.Count)
	}
	m.logViewer.Query = "aa"
	m.refreshLogMatches()
	if m.logViewer.Matches.Count != 2045953 {
		t.Fatal("query reused old counts", m.logViewer.Matches.Count)
	}
}

func TestLogViewerCountUsesSameAdmissionAsRows(t *testing.T) {
	for _, change := range []func(*operatorModel){
		func(*operatorModel) {},
		func(m *operatorModel) { m.service = "other" },
		func(m *operatorModel) { m.logs.Stale = true },
		func(m *operatorModel) { m.setObservation(m.observationScope(), observationPoll{Failures: 1}) },
		func(m *operatorModel) { m.focus = 0 },
	} {
		m := logsViewTestModel()
		change(&m)
		if m.rowCount() != len(m.displayRows()) {
			t.Fatal("typed count changed admission")
		}
	}
}

func TestLogViewerReentryRestoresDefaultFollow(t *testing.T) {
	m := logsFollowTestModel()
	m.initializeLogFollow()
	m.stopLogFollow()
	if !m.logViewer.FollowSet || m.followLogs {
		t.Fatal("same-view pause lost explicit choice")
	}
	m.initializeLogFollow()
	if m.followLogs {
		t.Fatal("read refresh resumed paused tail")
	}
	m.journey = "detail"
	m.stopLogFollow()
	m.journey = "logs"
	m.acceptPageSelection(m.ticket())
	m.initializeLogFollow()
	if !m.followLogs {
		t.Fatal("returning to Logs lost default follow")
	}
}

func TestLogViewerPreservesSourceTruncationNotices(t *testing.T) {
	m := logsViewTestModel()
	m.logs.Truncated = true
	m.logs.Rows[0].Truncated = true
	original := m.logs.Rows[0].Text
	m.enterLogViewer()
	view := m.View()
	if !strings.Contains(view, "truncated log window") || !strings.Contains(view, "Selected log text was truncated by Core") || m.logs.Rows[0].Text != original {
		t.Fatal("truncation disappeared or rewrote source", view)
	}
}

func TestLogViewerRecoveredReadStartsItsDefaultTail(t *testing.T) {
	m := logsFollowTestModel()
	m.pageSelections = nil
	m.logs.Stale = true
	scope := m.observationScope()
	m.setObservation(scope, observationPoll{InFlight: true, Serial: 1, Failures: 1})
	page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: "recovered", SourceRevision: "recovered", ExpiresAt: "2099-12-15T02:00:00.000Z", Rows: []api.OperatorLogRow{}}
	next, _ := m.Update(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: 1, Loaded: operatorLoaded{Ticket: m.ticket(), Data: page}})
	m = next.(operatorModel)
	if !m.followLogs || !m.followScheduled || !m.logViewer.FollowSet || !m.useFocusedLogView() || !strings.Contains(m.View(), "No logs yet") {
		t.Fatal("automatic read recovery lost default tail")
	}
}

func TestLogViewerWrappedTailKeepsShortPrecedingRows(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := logsFollowTestModel()
		m.width, m.height = size[0], size[1]
		m.logs.Rows = m.logs.Rows[:3]
		for i := range m.logs.Rows {
			m.logs.Rows[i].Text = fmt.Sprintf("short-tail-%d", i)
		}
		m.row = 2
		m.enterLogViewer()
		m.logViewer.Wrap = true
		m.followLogs = true
		view := m.View()
		for i := range 3 {
			if !strings.Contains(view, fmt.Sprintf("short-tail-%d", i)) {
				t.Fatal("wrapped tail hid preceding short row", view)
			}
		}
	}
}

func TestLogViewerQueryStaysOnlyWithItsAdmittedScope(t *testing.T) {
	m := logsFollowTestModel()
	m.logViewer.Query = "observed"
	m.refreshLogMatches()
	m.enterLogViewer()
	m.leaveLogViewer()
	m.enterLogViewer()
	if m.logViewer.Query != "observed" {
		t.Fatal("same-scope reopen discarded local query")
	}
	for _, change := range []func(*operatorModel){func(m *operatorModel) { m.service = "other" }, func(m *operatorModel) { m.epoch++ }, func(m *operatorModel) { m.logSearch = "source-selection" }, func(m *operatorModel) { m.binding.ActorBinding = "other-actor" }, func(m *operatorModel) { m.binding.InstanceBinding = "other-profile" }, func(m *operatorModel) { m.filters["logs"] = "stderr" }} {
		copy := m
		copy.filters = map[string]string{}
		change(&copy)
		copy.acceptPageSelection(copy.ticket())
		copy.refreshLogMatches()
		if copy.logViewer.Query != "" || copy.logViewer.MatchRowID != "" || copy.logViewer.Matches.Count != 0 {
			t.Fatal("query survived foreign selection")
		}
	}
}

func TestLogViewerSearchUsesVisibleSeparatorCoordinates(t *testing.T) {
	m := logsFollowTestModel()
	m.logs.Rows = m.logs.Rows[:1]
	m.logs.Rows[0].Text = "prefix\u2028WARN\u2029WARN"
	m.row = 0
	m.logViewer.Query = "warn"
	m.refreshLogMatches()
	m.logViewerMatch(true)
	first := strings.Index(operatorText(m.logs.Rows[0].Text), "WARN")
	if m.logViewer.MatchByte != first || m.logViewer.Matches.Count != 2 {
		t.Fatal("visible match/count coordinates diverged", m.logViewer.MatchByte, first)
	}
	m.logViewerMatch(true)
	second := strings.LastIndex(operatorText(m.logs.Rows[0].Text), "WARN")
	if m.logViewer.MatchByte != second {
		t.Fatal("next used raw source coordinates")
	}
}

func TestFuzzyLogViewerAdjacentOccurrenceNavigation(t *testing.T) {
 m:=logsViewTestModel();m.logs.Rows=[]api.OperatorLogRow{{RowID:"one",Text:"WARNWARN"}};m.row=0;m.logViewer.Query="WARN"
 m.logViewerMatch(true);if m.logViewer.MatchByte!=0 {t.Fatal("first occurrence skipped")}
 m.logViewerMatch(true);if m.logViewer.MatchByte!=4 {t.Fatal("adjacent occurrence skipped")}
 m.logViewerMatch(false);if m.logViewer.MatchByte!=0 {t.Fatal("previous occurrence skipped")}
}
