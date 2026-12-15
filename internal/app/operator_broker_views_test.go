package app

import (
	"context"
	"fmt"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func brokerFixture() operatorModel {
	m := stackFixture()
	m.ctx = context.Background()
	m.service = ""
	m.journey = "secrets_broker"
	m.width = 80
	m.height = 24
	m.secretsBroker = operatorPageState[api.OperatorSecretsBrokerRow]{Rows: []api.OperatorSecretsBrokerRow{
		{RowID: "alpha/TOKEN", Ref: "alpha/TOKEN", Provider: "local", Namespace: "alpha", Status: "present", ServiceIDs: []string{"demo-api", "demo-web"}},
		{RowID: "beta/TOKEN", Ref: "beta/TOKEN", Provider: "local", Namespace: "beta", Status: "missing", ServiceIDs: []string{}},
	}, Complete: true, Snapshot: "broker-snapshot", Expiry: "2099-12-07T00:00:00.000Z"}
	m.acceptPageSelection(m.ticket())
	return m
}
func brokerKey(m operatorModel, key string) (operatorModel, tea.Cmd) {
	var msg tea.KeyMsg
	switch key {
	case "enter":
		msg = tea.KeyMsg{Type: tea.KeyEnter}
	case "esc":
		msg = tea.KeyMsg{Type: tea.KeyEsc}
	case "left":
		msg = tea.KeyMsg{Type: tea.KeyLeft}
	case "right":
		msg = tea.KeyMsg{Type: tea.KeyRight}
	case "down":
		msg = tea.KeyMsg{Type: tea.KeyDown}
	default:
		msg = tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)}
	}
	next, cmd := m.Update(msg)
	return next.(operatorModel), cmd
}
func TestBrokerSectionsLevelAdmissionAndRestoration(t *testing.T) {
	m := brokerFixture()
	m.row = 2
	m.scroll = 1
	ticket := m.ticket()
	next, cmd := brokerKey(m, "enter")
	if cmd != nil || !next.brokerInspecting() || len(next.navigationSections()) != 5 {
		t.Fatal("missing read-only descent")
	}
	for _, key := range []string{"p", "t", "r", "f", "i", "left", "right"} {
		next, cmd = brokerKey(next, key)
		if cmd != nil || next.ticket() != ticket || next.navigationLevel() != 2 || next.draft.Dirty || next.journey != "secrets_broker" {
			t.Fatal("section movement changed authority", key)
		}
	}
	for _, key := range []string{"1", "5", "[", "]", "y", "e", "S", "enter"} {
		before := next.brokerSection
		next, cmd = brokerKey(next, key)
		if cmd != nil || next.brokerSection != before || next.navigationLevel() != 2 || next.draft.Dirty {
			t.Fatal("cross-level, copy or mutation key admitted", key)
		}
	}
	next, _ = brokerKey(next, "esc")
	if next.navigationLevel() != 1 || next.row != 2 || next.scroll != 1 || next.journey != "secrets_broker" {
		t.Fatal("parent selection lost")
	}
	m = brokerFixture()
	m.secretsBroker.Rows = nil
	next, cmd = brokerKey(m, "enter")
	if cmd != nil || !next.brokerInspecting() {
		t.Fatal("empty inventory hid sections")
	}
	for _, state := range []string{"loading", "denied", "foreign"} {
		m = brokerFixture()
		switch state {
		case "loading":
			m.loading = true
		case "denied":
			m.adminReadFailed(&api.OperatorPublicError{Code: "permission_denied"})
		case "foreign":
			m.epoch++
		}
		if m.localEnterAvailable() {
			t.Fatal("unadmitted state can open", state)
		}
	}
}
func TestBrokerReturnFollowsStableReferenceAfterReorder(t *testing.T) {
	m := brokerFixture()
	m.row = 1
	m.scroll = 0
	identity := m.observationSelectedIdentity()
	m, _ = brokerKey(m, "enter")
	m.secretsBroker.Rows[0], m.secretsBroker.Rows[1] = m.secretsBroker.Rows[1], m.secretsBroker.Rows[0]
	m.restoreObservationSelection(identity, 1)
	if m.row != 4 {
		t.Fatal("reference identity did not follow reorder")
	}
	m, _ = brokerKey(m, "esc")
	if m.row != 4 || m.scroll != 3 {
		t.Fatal("broker return restored obsolete presentation index", m.row, m.scroll)
	}
}

func TestBrokerExpiredCoverageBeforeTick(t *testing.T) {
	m := brokerFixture()
	m, _ = brokerKey(m, "enter")
	m.secretsBroker.Expiry = "2000-12-07T00:00:00.000Z"
	if m.secretsBroker.Stale || !strings.Contains(m.brokerScopeLabel(), "expired retained") || strings.Contains(m.brokerScopeLabel(), "complete admitted") {
		t.Fatal("expired coverage needs a periodic tick")
	}
	m.epoch++
	if strings.Contains(strings.Join(m.brokerContent(), "\n"), "alpha/TOKEN") {
		t.Fatal("expired foreign scope leaked")
	}
}

func TestBrokerMetadataSemanticsAndScope(t *testing.T) {
	m := brokerFixture()
	m, _ = brokerKey(m, "enter")
	for i := range operatorBrokerSections {
		m.brokerSection = i
		if !strings.Contains(m.navigationBreadcrumb(), " > "+operatorBrokerSections[i].Label) {
			t.Fatal("section breadcrumb missing")
		}
		content := strings.Join(m.brokerContent(), "\n")
		if i == 1 && (!strings.Contains(content, "local") || !strings.Contains(content, "not a provider catalogue") || !strings.Contains(content, "not reported by Core")) {
			t.Fatal("provider inference")
		}
		if i == 2 && (!strings.Contains(content, "demo-api") || !strings.Contains(content, "demo-web") || !strings.Contains(content, "beta/TOKEN")) {
			t.Fatal("relationship lost")
		}
		if i >= 3 && (!strings.Contains(content, "not reported by Core") || strings.Contains(content, "0 findings")) {
			t.Fatal("fabricated missing projection")
		}
		m.secretsBroker.Complete = false
		if !strings.Contains(strings.Join(m.brokerContent(), "\n"), "incomplete") {
			t.Fatal("partial scope presented complete")
		}
		m.secretsBroker.Complete = true
	}
	m.brokerSection = 0
	m.navigationItem = "captured-old-private-sentinel"
	m.secretsBroker.Rows[0].Ref = "alpha/NEW"
	if strings.Contains(m.View(), "captured-old") {
		t.Fatal("captured row leaked")
	}
	m.epoch++
	if strings.Contains(strings.Join(m.brokerContent(), "\n"), "alpha/NEW") {
		t.Fatal("foreign scope leaked")
	}
}
func TestBrokerSectionGoldenFrames(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			var frames strings.Builder
			for _, state := range []string{"admitted", "empty", "loading", "denied", "unavailable", "partial", "expired"} {
				for section := range operatorBrokerSections {
					m := brokerFixture()
					m.width, m.height = size[0], size[1]
					m, _ = brokerKey(m, "enter")
					m.brokerSection = section
					switch state {
					case "empty":
						m.secretsBroker.Rows = nil
					case "loading":
						m.loading = true
					case "denied":
						m.adminReadFailed(&api.OperatorPublicError{Code: "permission_denied"})
					case "unavailable":
						m.adminReadFailed(&api.OperatorPublicError{Code: "source_unavailable"})
					case "partial":
						m.secretsBroker.Complete = false
					case "expired":
						m.secretsBroker.Expiry = "2000-12-07T00:00:00.000Z"
					}
					view := ansi.Strip(m.View())
					if len(strings.Split(view, "\n")) > size[1] {
						t.Fatal("height overflow")
					}
					for _, line := range strings.Split(view, "\n") {
						if ansi.StringWidth(line) > size[0] {
							t.Fatal("width overflow")
						}
					}
					if state == "denied" && strings.Contains(view, "alpha/TOKEN") {
						t.Fatal("denied data leaked")
					}
					fmt.Fprintf(&frames, "=== %s / %s ===\n%s\n", state, operatorBrokerSections[section].Label, view)
				}
			}
			teatest.RequireEqualOutput(t, []byte(frames.String()))
		})
	}
}
