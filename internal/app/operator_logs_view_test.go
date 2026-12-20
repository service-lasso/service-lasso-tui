package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func logsViewTestModel() operatorModel {
	m := operatorModel{epoch: 1, service: "echo-service", journey: "logs", focus: 1, width: 80, height: 24, binding: selectedOperatorTestContext("a"), filters: map[string]string{"logs": "combined"}}
	m.logs = operatorPageState[api.OperatorLogRow]{Snapshot: "current-snapshot", Revision: "current-revision", Complete: true, Expiry: time.Now().UTC().Add(time.Minute).Format("2006-01-02T15:04:05.000Z")}
	for index := 0; index < 30; index++ {
		m.logs.Rows = append(m.logs.Rows, api.OperatorLogRow{RowID: fmt.Sprintf("row-%d", index), ServiceID: m.service, Stream: "stdout", Time: "2026-11-28T13:04:05.123Z", Text: fmt.Sprintf("observed log row %d", index)})
	}
	m.acceptPageSelection(m.ticket())
	return m
}

func TestOperatorLogsViewBoundsSelectionAndMetadata(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 32}, {60, 18}} {
		m := logsViewTestModel()
		m.width, m.height, m.row = size[0], size[1], 27
		view := ansi.Strip(m.View())
		for _, want := range []string{"echo-service", "▌    l Logs", "TIME (UTC)", "STREAM", "TEXT", "> 13:04:05.123", "Selected log · 28 of 30", "2026-11-28T13:04:05.123Z", "combined"} {
			if !strings.Contains(view, want) {
				t.Fatalf("%dx%d missing %q\n%s", m.width, m.height, want, view)
			}
		}
		if m.width >= 80 {
			if !strings.Contains(view, "observed log row 27") {
				t.Fatalf("%dx%d missing full selected log row\n%s", m.width, m.height, view)
			}
		} else if !strings.Contains(view, "observed log") || !strings.Contains(view, "row 27") {
			t.Fatalf("%dx%d missing wrapped selected log row\n%s", m.width, m.height, view)
		}
		for _, retired := range []string{"Stack > echo-service > Logs", "[l Logs]", "L2 ·"} {
			if strings.Contains(view, retired) {
				t.Fatalf("%dx%d rendered retired chrome %q\n%s", m.width, m.height, retired, view)
			}
		}
		lines := strings.Split(view, "\n")
		if len(lines) != m.height {
			t.Fatalf("height got %d want %d", len(lines), m.height)
		}
		for _, line := range lines {
			if ansi.StringWidth(line) > m.width {
				t.Fatalf("width overflow %q", line)
			}
		}
		m.logSearch = "observed"
		if view := ansi.Strip(m.View()); !strings.Contains(view, "Search observed") {
			t.Fatalf("active source search was not visible:\n%s", view)
		}
	}
}

func TestOperatorLogsViewCurrentSelectionAndReadStates(t *testing.T) {
	cases := []struct {
		name   string
		change func(*operatorModel)
		want   string
	}{
		{"empty", func(m *operatorModel) { m.logs.Rows = nil }, "No logs in this observation."},
		{"loading", func(m *operatorModel) { m.loading = true }, "Loading"},
		{"partial", func(m *operatorModel) { m.logs.Complete = false }, "partial observation"},
		{"truncated", func(m *operatorModel) { m.logs.Truncated = true }, "source truncated"},
		{"stale", func(m *operatorModel) { m.logs.Stale = true }, "Stale retained logs"},
		{"expired", func(m *operatorModel) { m.logs.Expiry = "2000-01-01T00:00:00Z" }, "Stale retained logs"},
		{"failed", func(m *operatorModel) { m.errorText = "Read unavailable" }, "Read failed"},
	}
	for _, item := range cases {
		t.Run(item.name, func(t *testing.T) {
			m := logsViewTestModel()
			item.change(&m)
			if view := m.View(); !strings.Contains(view, item.want) {
				t.Fatalf("missing %q\n%s", item.want, view)
			}
		})
	}
	for _, change := range []func(*operatorModel){
		func(m *operatorModel) { m.service = "other-service" },
		func(m *operatorModel) { m.logSearch = "new search" },
		func(m *operatorModel) { m.filters["logs"] = "stderr" },
		func(m *operatorModel) { m.epoch++ },
	} {
		m := logsViewTestModel()
		change(&m)
		view := m.View()
		if strings.Contains(view, "observed log row") || !strings.Contains(view, "Waiting for logs for the selected service.") {
			t.Fatalf("foreign selection retained row data\n%s", view)
		}
	}
}

func TestOperatorLogsViewEscapesLiteralTextAndPreservesOriginal(t *testing.T) {
	m := logsViewTestModel()
	text := "literal\x1b[31m\nline\t界" + strings.Repeat("界", 100)
	m.logs.Rows = []api.OperatorLogRow{{RowID: "row", ServiceID: m.service, Stream: "stderr", Time: "2026-11-28T13:04:05.123Z", Text: text, Truncated: true}}
	view := m.View()
	if strings.ContainsRune(view, '\x1b') || !strings.Contains(view, `literal\x1b[31m\nline\t界`) || !strings.Contains(view, "source truncated") {
		t.Fatalf("literal text or truncation was not safely rendered\n%s", view)
	}
	for _, line := range strings.Split(view, "\n") {
		if ansi.StringWidth(line) > m.width {
			t.Fatal("Unicode width overflow")
		}
	}
	if m.logs.Rows[0].Text != text {
		t.Fatal("rendering mutated original log text")
	}
}

func TestOperatorLogsViewRetainsSafetyFallback(t *testing.T) {
	for _, change := range []func(*operatorModel){
		func(m *operatorModel) { m.draft.Dirty = true },
		func(m *operatorModel) { m.logSearchDraft = &operatorDraft{Text: "query"} },
		func(m *operatorModel) { m.operation = &api.OperatorReadback{} },
		func(m *operatorModel) { m.warning = "Original warning" },
		func(m *operatorModel) { m.custodyWarning = "Original custody" },
		func(m *operatorModel) { m.terminalRefreshWarning = "Original read warning" },
		func(m *operatorModel) { m.fieldErrors = []api.OperatorFieldError{{Selector: "field"}} },
		func(m *operatorModel) { m.focus = 0 },
		func(m *operatorModel) { m.width = 40 },
	} {
		m := logsViewTestModel()
		change(&m)
		if m.useLogsView() {
			t.Fatal("primary Logs view hid original safety or navigation state")
		}
	}
}
