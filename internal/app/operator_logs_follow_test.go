package app

import (
	"context"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func logsFollowTestModel() operatorModel {
	m := logsViewTestModel()
	m.ctx = context.Background()
	m.discovery = &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{
		ID: "read_logs", Availability: api.OperatorAvailability{Supported: true, Available: true},
	}}}
	return m
}

func logsFollowKey(m operatorModel, key rune) operatorModel {
	updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{key}})
	return updated.(operatorModel)
}

func TestOperatorLogStreamCycleExcludesDeclared(t *testing.T) {
	want := []string{"combined", "stdout", "stderr"}
	values := operatorFilterValues("logs")
	if strings.Join(values, ",") != strings.Join(want, ",") {
		t.Fatalf("logs stream cycle = %v, want %v", values, want)
	}
	m := logsFollowTestModel()
	seen := []string{}
	for index := 0; index < len(want)+1; index++ {
		seen = append(seen, m.filter())
		m = logsFollowKey(m, 'f')
	}
	if strings.Join(seen, ",") != "combined,stdout,stderr,combined" {
		t.Fatalf("logs stream cycle visited %v", seen)
	}
}

func TestOperatorLogFollowFTogglesAndOwnsOneTimer(t *testing.T) {
	m := logsFollowTestModel()
	m.enterLogViewer()
	m.followTimer = 7
	updated, command := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'f'}})
	m = updated.(operatorModel)
	if command == nil || !m.followLogs || !m.followScheduled || m.followTimer != 8 {
		t.Fatal("f did not start an owned follow timer")
	}
	updated, command = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'f'}})
	m = updated.(operatorModel)
	if command != nil || m.followLogs || m.followScheduled || m.followTimer <= 8 {
		t.Fatal("second f did not stop follow and retire its timer")
	}
}

func TestOperatorLogFollowTickReadsOnlyWhenNotLoadingAndInLogs(t *testing.T) {
	m := logsFollowTestModel()
	m.enterLogViewer()
	m = logsFollowKey(m, 'f')
	m.loading = true
	request := m.request
	updated, command := m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer})
	m = updated.(operatorModel)
	if command == nil || !m.followLogs || m.request != request || !m.followScheduled {
		t.Fatal("loading tick was not skipped in favour of the next timer")
	}

	m.loading = false
	request = m.request
	updated, command = m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer})
	m = updated.(operatorModel)
	if command == nil || !m.loading || m.request != request+1 {
		t.Fatal("eligible tick did not issue one admitted page-one read")
	}

	m.loading = false
	m.journey = "inbox"
	request = m.request
	updated, command = m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer})
	m = updated.(operatorModel)
	if command != nil || m.followLogs || m.request != request {
		t.Fatal("tick outside the Logs journey issued a read")
	}
}

func TestOperatorLogFollowIgnoresStaleSequence(t *testing.T) {
	m := logsFollowTestModel()
	m.followLogs = true
	m.followTimer = 4
	m.followScheduled = true
	request := m.request
	updated, command := m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: 3})
	m = updated.(operatorModel)
	if command != nil || !m.followLogs || !m.followScheduled || m.request != request {
		t.Fatal("stale follow tick changed state or issued a read")
	}
	updated, command = m.Update(operatorFollowTick{Epoch: m.epoch + 1, Sequence: 4})
	m = updated.(operatorModel)
	if command != nil || !m.followLogs || m.request != request {
		t.Fatal("foreign connection follow tick was admitted")
	}
}

func TestOperatorLogFollowStopsOnJourneyServiceConnectionAndPaging(t *testing.T) {
	t.Run("journey", func(t *testing.T) {
		m := logsFollowTestModel()
		m.followLogs = true
		m.changeView(true)
		if m.followLogs || m.journey == "logs" {
			t.Fatal("journey change retained follow")
		}
	})
	t.Run("service", func(t *testing.T) {
		m := logsFollowTestModel()
		m.followLogs = true
		m.journey = "overview"
		m.services = operatorPageState[api.OperatorService]{Snapshot: "services", Complete: true, Rows: []api.OperatorService{{ServiceID: "other-service"}}}
		m.acceptPageSelection(m.ticket())
		m.row = 0
		m.openStackService("detail")
		if m.followLogs || m.service != "other-service" {
			t.Fatal("service change retained follow")
		}
	})
	t.Run("connection", func(t *testing.T) {
		m := logsFollowTestModel()
		m.followLogs = true
		m.applySessionConnection(nil, "another-profile")
		if m.followLogs {
			t.Fatal("session connection change retained follow")
		}
	})
	t.Run("paging", func(t *testing.T) {
		m := logsFollowTestModel()
		m.followLogs = true
		m.loading = true
		m = logsFollowKey(m, 'n')
		if m.followLogs {
			t.Fatal("n did not turn follow off")
		}
	})
}

func TestOperatorLogsExpiredCursorRestartsOnceFromNewestPage(t *testing.T) {
	for _, code := range []string{"snapshot_expired", "source_replaced"} {
		t.Run(code, func(t *testing.T) {
			m := logsFollowTestModel()
			cursor := "stale-cursor"
			request := m.request
			updated, command := m.Update(operatorLoaded{Ticket: m.ticket(), Cursor: &cursor, Err: &api.OperatorPublicError{Code: code}})
			m = updated.(operatorModel)
			if command == nil || m.logsNotice != operatorLogsRestartNotice || !m.loading || m.request != request+1 {
				t.Fatal("expired cursor did not restart once from page one with a notice")
			}
			updated, command = m.Update(operatorLoaded{Ticket: m.ticket(), Cursor: nil, Err: &api.OperatorPublicError{Code: code}})
			m = updated.(operatorModel)
			if command != nil || m.loading {
				t.Fatal("fresh page-one failure chained another automatic restart")
			}
		})
	}
}

func TestOperatorLogsViewShowsFollowingAndNoticeSafely(t *testing.T) {
	m := logsFollowTestModel()
	m.width, m.height = 200, 30
	m.followLogs = true
	m.logsNotice = operatorLogsRestartNotice
	view := m.View()
	if !strings.Contains(view, "following") || !strings.Contains(view, operatorLogsRestartNotice) {
		t.Fatalf("logs status lost follow state or notice\n%s", view)
	}
	m.logsNotice = "private\x1b[31mnotice"
	view = m.View()
	if strings.ContainsRune(view, '\x1b') || !strings.Contains(view, `private\x1b[31mnotice`) {
		t.Fatal("logs notice was not escaped at the rendering boundary")
	}
}
