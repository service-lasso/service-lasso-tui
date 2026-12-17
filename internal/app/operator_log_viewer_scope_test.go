package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func logViewerUpdate(m operatorModel, key tea.KeyMsg) operatorModel {
	next, _ := m.Update(key)
	return next.(operatorModel)
}
func TestLogViewerReducerScopeAndOneLevelEscape(t *testing.T) {
	m := logsFollowTestModel()
	m.navigationParent = &operatorNavigationFrame{Journey: "overview", Row: 2}
	m.row, m.scroll = 4, 2
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationLevel() != 3 || !m.logViewer.Active || m.keyScope().Task != "log-viewer" {
		t.Fatal("Enter failed to focus viewer", m.keyScope())
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyRight}, logViewerRune("2"), logViewerRune("c"), logViewerRune("S"), logViewerRune("X"), logViewerRune("R"), logViewerRune("L"), logViewerRune("D")} {
		m = logViewerUpdate(m, key)
	}
	if m.journey != "logs" || m.navigationLevel() != 3 {
		t.Fatal("viewer key changed section/view")
	}
	m = logViewerUpdate(m, logViewerRune("/"))
	m = logViewerUpdate(m, logViewerRune("q?:"))
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyCtrlK})
	if m.logViewer.Search == nil || m.logViewer.Search.Text != "q?:" || m.palette != nil || m.helpOpen {
		t.Fatal("focused search escaped")
	}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.logViewer.Active || m.row != 4 || m.scroll != 2 {
		t.Fatal("search Escape failed exact L2 restoration", m.navigationLevel(), m.row, m.scroll)
	}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 1 || m.journey != "overview" || m.row != 2 {
		t.Fatal("second Escape failed L1 restoration")
	}
}
func TestLogViewerReducerLiveOwnerAndLiteralFooter(t *testing.T) {
	m := logsFollowTestModel()
	m.initializeLogFollow()
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	before := m.request
	updated, _ := m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer})
	m = updated.(operatorModel)
	if !m.loading || m.request != before+1 {
		t.Fatal("focused viewer paused its own live tail")
	}
	m.loading = false
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m.width, m.height = size[0], size[1]
		view := ansi.Strip(m.View())
		if !strings.Contains(view, "echo-service") || !strings.Contains(view, "L3 · Logs viewer") || !strings.Contains(view, "f Pause") || strings.Contains(view, "L3 · Stack >") || strings.Contains(view, "SERVICE  ") || strings.Contains(view, "1–6 views") || strings.Contains(view, "[l Logs]") {
			t.Fatal("wrong scoped chrome", view)
		}
		for _, line := range strings.Split(view, "\n") {
			if ansi.StringWidth(line) > m.width {
				t.Fatal("viewer overflow")
			}
		}
	}
	m = logViewerUpdate(m, logViewerRune("/"))
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "Enter find") || strings.Contains(view, "Ctrl+C") || strings.Contains(view, "f Pause") {
		t.Fatal("search footer leaked viewer keys", view)
	}
	if m.observationEligible() {
		t.Fatal("search acquired background read owner")
	}
}
func TestLogViewerReducerEscapeUsesTrimmedStableIdentity(t *testing.T) {
	m := logsFollowTestModel()
	m.logViewer.Tail = operatorLogBuffer{Scope: m.pageSelection(), Rows: logBufferRows(0, 10000)}
	m.row = 100
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	m.logViewer.Tail.merge(m.pageSelection(), logBufferRows(9999, 10025))
	m.row = 9999
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.logViewerRows()[m.row].RowID != "100" {
		t.Fatal("generic task origin retargeted trimmed row", m.row)
	}
}

func TestLogViewerSearchCtrlCAndRetainedOperationScope(t *testing.T) {
	m := logsFollowTestModel()
	m.draft = operatorDraft{Dirty: true, Sent: true, Text: "retained phrase"}
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "retained", Status: "succeeded", ActionID: "service_start"}}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	if !m.logViewer.Active || !strings.Contains(m.View(), "retained") {
		t.Fatal("operation custody prevented reading logs")
	}
	m = logViewerUpdate(m, logViewerRune("/"))
	_, command := m.Update(tea.KeyMsg{Type: tea.KeyCtrlC})
	if command == nil {
		t.Fatal("focused query swallowed CtrlC")
	}
	if _, ok := command().(tea.QuitMsg); !ok {
		t.Fatal("CtrlC did not quit")
	}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.navigationTaskOpen || m.draft.Text != "retained phrase" || m.operation.Operation.OperationID != "retained" {
		t.Fatal("viewer exit lost custody or retained L3")
	}
}

func TestLogViewerFeedbackReceiptReplay(t *testing.T) {
	m := logsFollowTestModel()
	m.navigationParent = &operatorNavigationFrame{Journey: "overview", Row: 1}
	rows := []api.OperatorLogRow{
		{RowID: "feedback-log-1", ServiceID: m.service, RunID: "feedback-log-run", Time: "2026-12-15T02:00:00.000Z", Stream: "stdout", Text: "ready"},
		{RowID: "feedback-log-2", ServiceID: m.service, RunID: "feedback-log-run", Time: "2026-12-15T02:00:01.000Z", Stream: "stderr", Text: "WARN request slowed"},
		{RowID: "feedback-log-3", ServiceID: m.service, RunID: "feedback-log-run", Time: "2026-12-15T02:00:02.000Z", Stream: "stdout", Text: "request recovered"},
	}
	updated, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: api.OperatorPage[api.OperatorLogRow]{SnapshotID: "feedback-logs", SourceRevision: "feedback-logs-v1", ExpiresAt: "2099-12-15T02:00:00.000Z", Rows: rows}})
	m = updated.(operatorModel)
	if !m.followLogs || m.row != 2 {
		t.Fatal("admitted receipt did not default to latest row")
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyEnter}, logViewerRune("f"), logViewerRune("/"), logViewerRune("warn"), {Type: tea.KeyEnter}} {
		m = logViewerUpdate(m, key)
	}
	if m.navigationLevel() != 3 || m.row != 1 || m.logViewer.Matches.Count != 1 || m.logViewer.Search != nil {
		t.Fatal("local highlight replay failed")
	}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.row != 2 {
		t.Fatal("feedback viewer return did not restore its row")
	}
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 1 || m.row != 1 {
		t.Fatal("feedback Stack return did not restore its row")
	}
}

func TestLogViewerDelayedStreamReceiptRetiresOnlyPriorQuery(t *testing.T) {
	m := logsFollowTestModel()
	m.logViewer.Query = "previous-stream"
	m.refreshLogMatches()
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	m = logViewerUpdate(m, logViewerRune("s"))
	if !m.loading || !m.logViewer.Active || strings.Contains(m.logViewerStatus(), "previous-stream") {
		t.Fatal("old query survived pending stream change")
	}
	m = logViewerUpdate(m, logViewerRune("/"))
	if m.logViewer.Search == nil || m.logViewer.Search.Text != "" {
		t.Fatal("new stream seeded old search")
	}
	m = logViewerUpdate(m, logViewerRune("new-query"))
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	rows := []api.OperatorLogRow{{RowID: "new-stream-row", ServiceID: m.service, RunID: "new-run", Stream: "stdout", Text: "new-query"}}
	next, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: api.OperatorPage[api.OperatorLogRow]{SnapshotID: "stream", SourceRevision: "stream-v1", ExpiresAt: "2099-12-15T02:00:00.000Z", Rows: rows}})
	m = next.(operatorModel)
	if m.logViewer.Query != "new-query" || m.logViewer.Matches.Count != 1 {
		t.Fatal("new admitted stream lost its staged query", m.logViewer.Query, m.logViewer.Matches.Count)
	}
}
