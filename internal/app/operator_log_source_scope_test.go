package app

import (
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestLogSourceSearchRetiresReadTaskWithDispatchedCustody(t *testing.T) {
	for _, key := range []tea.KeyMsg{{Type: tea.KeyEsc}, {Type: tea.KeyEnter}} {
		t.Run(key.String(), func(t *testing.T) {
			m := logsFollowTestModel()
			m.row, m.scroll = 7, 3
			m.draft = operatorDraft{Dirty: true, Sent: true, Action: "declared_action_run", Input: []byte("retained-input"), Text: "retained-phrase"}
			m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "retained-operation", Status: "running", ActionID: "declared_action_run"}}
			held := m.operation
			m.saved = []byte("retained-record")
			m.custodyBlocked = true
			m.custodyWarning = "retained-warning"
			original, err := privateOperatorDraftSnapshot(m.draft)
			if err != nil {
				t.Fatal(err)
			}
			next, _ := m.Update(logViewerRune("/"))
			m = next.(operatorModel)
			if m.navigationLevel() != 3 || m.logSearchDraft == nil {
				t.Fatal("source search did not own L3")
			}
			view := ansi.Strip(m.View())
			if strings.Contains(view, "[l Logs]") || strings.Contains(view, "←/→/letters sections") || strings.Contains(m.navigationFooter(), "r status") || !strings.Contains(m.navigationFooter(), "Enter search") {
				t.Fatal("source field leaked section/status keys", view)
			}
			next, _ = m.Update(logViewerRune("find-word"))
			m = next.(operatorModel)
			next, command := m.Update(key)
			m = next.(operatorModel)
			after, err := privateOperatorDraftSnapshot(m.draft)
			if err != nil || string(after) != string(original) || m.operation != held || !m.custodyBlocked || m.custodyWarning != "retained-warning" || string(m.saved) != "retained-record" {
				t.Fatal("read task changed dispatched custody")
			}
			if m.navigationLevel() != 2 || m.journey != "logs" || m.logSearchDraft != nil || m.navigationTaskOpen || m.navigationTaskOrigin != nil {
				t.Fatal("read task failed to return to L2")
			}
			if key.Type == tea.KeyEsc && (command != nil || m.row != 7 || m.scroll != 3 || m.logSearch != "") {
				t.Fatal("declined source search lost original position/query")
			}
			if key.Type == tea.KeyEnter && (command == nil || m.logSearch != "find-word") {
				t.Fatal("source query was not read through the existing loader")
			}
		})
	}
}

func TestLogViewerViewKeepsQueryAndCustodyVisible(t *testing.T) {
	m := logsViewTestModel()
	m.width, m.height = 80, 24
	m.enterLogViewer()
	m.logViewer.Search = &operatorDraft{Text: "typed-local-query", Dirty: true}
	m.draft = operatorDraft{Sent: true, Dirty: true}
	m.custodyWarning = "custody-retained"
	m.warning = "operation-retained"
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "original-operation", ActionID: "start", Status: "running", Phase: "execute"}, Result: &api.OperatorResult{Summary: "original-result"}}
	view := ansi.Strip(m.View())
	for _, want := range []string{"typed-local-query", "custody-retained", "operation-retained", "original-operation", "running/execute", "original-result"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q: %s", want, view)
		}
	}
	if strings.Contains(view, "[l Logs]") {
		t.Fatal("L3 leaked tabs")
	}
}

func TestLogViewerAgedPausedNormalViewKeepsHighlight(t *testing.T) {
	t.Setenv("NO_COLOR", "")
	withForcedColor(t, true)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := logsFollowTestModel()
		m.width, m.height = size[0], size[1]
		now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
		m.observationClock = func() time.Time { return now }
		m.logs.Expiry = "2099-12-15T02:00:00.000Z"
		m.logs.Rows = m.logs.Rows[:1]
		m.logs.Rows[0].Text = "WARN aged selected log"
		m.enterLogViewer()
		m.followLogs = false
		m.logViewer.Query = "warn"
		m.refreshLogMatches()
		m.logViewerMatch(true)
		m.setObservation(m.observationScope(), observationPoll{Observed: now.Add(-3 * time.Second), Displayed: now.Add(-3 * time.Second), RetentionAllowed: true})
		if !m.observationRetained(now) {
			t.Fatal("fixture did not cross retained threshold")
		}
		theme := operatorUITheme()
		highlight := theme.Paint("WARN", theme.Bg, theme.Accent)
		frame := m.View()
		if !strings.Contains(frame, highlight) || !strings.Contains(ansi.Strip(frame), "Retained admitted logs") {
			t.Fatal("retained compositor erased local highlight or read state", frame)
		}
	}
}
