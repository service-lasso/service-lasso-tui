package app

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func observationDetailFixture(t *testing.T) (operatorModel, *int) {
	t.Helper()
	_, discovery, detail := terminalRefreshFixture(t)
	discovery.Capabilities = append(discovery.Capabilities, api.OperatorCapability{ID: "read_overview", Availability: api.OperatorAvailability{Supported: true, Available: true}})
	binding := selectedOperatorTestContext("a")
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != "GET" {
			t.Error("observation performed mutation")
		}
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding})
		case "/api/operator/v2/services":
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorService]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: api.OperatorPage[api.OperatorService]{SnapshotID: "settled-stack", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorService{detail.Summary}}})
		case "/api/operator/v2/services/root":
			reads++
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: detail})
		default:
			t.Errorf("unexpected read %s", r.URL.Path)
			w.WriteHeader(404)
		}
	}))
	t.Cleanup(server.Close)
	client, err := api.NewClient(server.URL, server.Client(), "source-token")
	if err != nil {
		t.Fatal(err)
	}
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, selection: 2, request: 3, journey: "detail", service: "root", binding: binding, discovery: &discovery, detail: &detail, focus: 1}
	m.acceptPageSelection(m.ticket())
	return m, &reads
}
func TestObservationReadDoesNotOwnForeground(t *testing.T) {
	m, reads := observationDetailFixture(t)
	now := time.Now()
	ticket := m.ticket()
	m.row = 2
	m.scroll = 1
	cmd := m.observeVisible(now)
	if cmd == nil || m.loading || m.ticket() != ticket {
		t.Fatal("background read acquired foreground")
	}
	if m.observeVisible(now.Add(10*time.Second)) != nil || m.load(nil) != nil {
		t.Fatal("overlapping same-resource read")
	}
	message := cmd().(operatorObserved)
	if message.Loaded.Err != nil || *reads != 1 {
		t.Fatalf("read failed: %v", message.Loaded.Err)
	}
	m.acceptObservation(message, now)
	if m.detail == nil || m.ticket() != ticket || m.observations[m.observationScope()].Observed != now || m.loading {
		t.Fatal("background publication changed owner")
	}
	if m.observeVisible(now.Add(time.Second)) != nil {
		t.Fatal("early service read")
	}
	if m.observeVisible(now.Add(2*time.Second)) == nil {
		t.Fatal("service cadence absent")
	}
}
func TestObservationLateScopeAndEditorFence(t *testing.T) {
	for _, change := range []struct {
		name string
		run  func(*operatorModel)
	}{{"request", func(m *operatorModel) { m.request++ }}, {"service", func(m *operatorModel) { m.service = "other" }}, {"profile", func(m *operatorModel) { m.epoch++; m.binding = selectedOperatorTestContext("b") }}, {"editor", func(m *operatorModel) { m.draft.Dirty = true }}} {
		t.Run(change.name, func(t *testing.T) {
			m, _ := observationDetailFixture(t)
			now := time.Now()
			message := m.observeVisible(now)().(operatorObserved)
			original := m.detail
			change.run(&m)
			m.acceptObservation(message, now)
			if m.detail != original {
				t.Fatal("late result replaced current data")
			}
		})
	}
}
func TestObservationFailureRecoveryRetainsLastGood(t *testing.T) {
	m, _ := observationDetailFixture(t)
	now := time.Now()
	original := m.detail
	scope := m.observationScope()
	m.setObservation(scope, observationPoll{Observed: now.Add(-12 * time.Second)})
	message := m.observeVisible(now)().(operatorObserved)
	message.Loaded.Err = errors.New("private-observation-cause")
	m.acceptObservation(message, now)
	if m.detail != original || !m.formReadFailed() || !strings.Contains(m.observationStatus(now), "stale 12s") || strings.Contains(m.observationStatus(now), "private") {
		t.Fatal("failed read lost safe last-good status")
	}
	if m.observeVisible(now.Add(500*time.Millisecond)) != nil {
		t.Fatal("retry too early")
	}
	message = m.observeVisible(now.Add(time.Second))().(operatorObserved)
	m.acceptObservation(message, now.Add(time.Second))
	if m.formReadFailed() || m.observationStatus(now.Add(time.Second)) != "● live 2s" {
		t.Fatal("recovery did not restore live state")
	}
}
func TestObservationHiddenPauseAndFavorites(t *testing.T) {
	m := monitorFixture(t)
	now := time.Now()
	m.favoritesOnly = true
	if m.observeVisible(now) == nil {
		t.Fatal("favorites not live")
	}
	m = monitorFixture(t)
	m.overviewPaused = true
	if m.observeVisible(now) != nil {
		t.Fatal("Space pause ignored")
	}
	m, _ = observationDetailFixture(t)
	m.draft.Dirty = true
	if m.observeVisible(now) != nil {
		t.Fatal("editor read admitted")
	}
	m.draft.Dirty = false
	m.terminal = &operatorTerminalViewState{}
	if m.observeVisible(now) != nil {
		t.Fatal("terminal owner bypassed")
	}
}
func TestObservationRetainedPagesKeepSeparatePreview(t *testing.T) {
	m := monitorFixture(t)
	now := time.Now()
	m.services.seenCursors = map[string]bool{"private-cursor": true}
	cursor := "continuation"
	m.services.Next = &cursor
	scope := m.observationScope()
	p := observationPoll{Observed: now.Add(-time.Minute)}
	serial, _ := p.begin(now, 5*time.Second, true, false)
	m.setObservation(scope, p)
	page := api.OperatorPage[api.OperatorService]{SnapshotID: "fresh-first", SourceRevision: "fresh-revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorService{m.services.Rows[0]}}
	oldSnapshot, oldCount := m.services.Snapshot, len(m.services.Rows)
	msg := operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: page}}}
	m.acceptObservation(msg, now)
	if m.services.Snapshot != oldSnapshot || len(m.services.Rows) != oldCount || m.services.Next != &cursor {
		t.Fatal("live preview replaced retained cursor")
	}
	preview := m.observationPreviews[scope].Data.(operatorOverviewRead)
	if preview.Page.SnapshotID != "fresh-first" || !strings.Contains(m.observationStatus(now), "retained pages") {
		t.Fatal("fresh preview missing or indistinct")
	}
	// Explicit refresh replaces the old paging session as before.
	updated, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: page}})
	m = updated.(operatorModel)
	if m.services.Snapshot != "fresh-first" || m.observationPaged() {
		t.Fatal("explicit first-page refresh retained old session")
	}
}
func TestObservationTimerAndBootRetryOwnership(t *testing.T) {
	m, _ := observationDetailFixture(t)
	if m.nextObservationTick() == nil || m.nextObservationTick() != nil {
		t.Fatal("duplicate timer")
	}
	serial := m.observationTimer
	updated, command := m.Update(operatorObservationTick{Epoch: m.epoch - 1, Serial: serial, At: time.Now()})
	m = updated.(operatorModel)
	if command != nil || !m.observationScheduled {
		t.Fatal("foreign timer consumed owner")
	}
	m.discovery = nil
	m.bootInFlight = false
	m.observationBootstrap = observationPoll{Due: time.Now().Add(time.Hour)}
	updated, command = m.Update(operatorObservationTick{Epoch: m.epoch, Serial: serial, At: time.Now()})
	m = updated.(operatorModel)
	if command == nil || m.bootInFlight {
		t.Fatal("bootstrap backoff bypassed or timer lost")
	}
	serial = m.observationTimer
	updated, command = m.Update(operatorObservationTick{Epoch: m.epoch, Serial: serial, At: time.Now().Add(2 * time.Hour)})
	m = updated.(operatorModel)
	if command == nil || !m.bootInFlight {
		t.Fatal("offline bootstrap never retries")
	}
}
func TestObservationMessagePrivacy(t *testing.T) {
	data, _ := json.Marshal(operatorObserved{Scope: observationScope{Selection: operatorPageSelection{Search: "private-search", Binding: selectedOperatorTestContext("private-context")}}, Loaded: operatorLoaded{Err: errors.New("private-error")}})
	if strings.Contains(string(data), "private") {
		t.Fatal(string(data))
	}
}
func TestObservationDoesNotChangeOperationPoll(t *testing.T) {
	m, _ := observationDetailFixture(t)
	op, _, _ := terminalRefreshFixture(t)
	op.Outcome = nil
	op.Status = "running"
	m.operation = &api.OperatorReadback{Operation: op}
	m.pollScheduled = true
	m.pollTimer = 9
	m.pollRequest = 4
	m.saved = []byte("custody")
	m.observeVisible(time.Now())
	if !m.pollScheduled || m.pollTimer != 9 || m.pollRequest != 4 || string(m.saved) != "custody" {
		t.Fatal("observation took durable polling custody")
	}
	if _, ok := tea.Msg(operatorObservationTick{}).(operatorTick); ok {
		t.Fatal("tick types conflated")
	}
}

func TestObservationSettlementRefreshIsReadOnlyAndScoped(t *testing.T) {
	m, _ := observationDetailFixture(t)
	operation, _, _ := terminalRefreshFixture(t)
	m.operation = &api.OperatorReadback{Operation: operation}
	m.saved = []byte("original-custody")
	ticket := m.ticket()
	detail := m.detail
	now := time.Now()
	command := m.observeSettlementStack(now)
	if command == nil || m.loading || m.ticket() != ticket {
		t.Fatal("settlement Stack stole foreground")
	}
	if m.observeSettlementStack(now) != nil {
		t.Fatal("settlement duplicate")
	}
	msg := command().(operatorObserved)
	if !msg.Settlement || msg.Loaded.Err != nil {
		t.Fatalf("settlement read failed: %v", msg.Loaded.Err)
	}
	m.acceptObservation(msg, now)
	if m.detail != detail || m.ticket() != ticket || string(m.saved) != "original-custody" || m.operation.Operation.OperationID != operation.OperationID {
		t.Fatal("settlement changed custody or foreground")
	}
	preview := m.observationPreviews[msg.Scope].Data.(operatorOverviewRead)
	if preview.Page.SnapshotID != "settled-stack" || m.observations[msg.Scope].Observed != now {
		t.Fatal("missing admitted settled Stack receipt")
	}
}
