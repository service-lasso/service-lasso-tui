package app

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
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
	if m.observeVisible(now.Add(10*time.Second)) != nil {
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

func TestObservationPreviewNeverPublishesMetadataIntoRetainedRows(t *testing.T) {
	m := monitorFixture(t)
	now := time.Now()
	m.services.seenCursors = map[string]bool{"owned": true}
	scope := m.observationScope()
	p := observationPoll{}
	serial, _ := p.begin(now, 5*time.Second, true, false)
	m.setObservation(scope, p)
	service := m.services.Rows[0]
	favorite := true
	revision := "revision"
	old := operatorMetaObservation{Key: operatorMetaKey{m.epoch, m.binding, service.ServiceID, service.Generation}, Ticket: m.ticket(), Value: api.OperatorMeta{ServiceID: service.ServiceID, SourceRevision: &revision, Favorite: &favorite, Availability: api.OperatorAvailability{Supported: true, Available: true}}}
	m.acceptMetadata(old)
	unfavorite := false
	fresh := old
	fresh.Value.Favorite = &unfavorite
	page := api.OperatorPage[api.OperatorService]{SnapshotID: "fresh", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorService{service}}
	msg := operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: page, Metadata: []operatorMetaObservation{fresh}}}}
	m.acceptObservation(msg, now)
	if m.metadataCurrent[service.ServiceID].Value.Favorite != old.Value.Favorite || m.metadata[old.Key].Value.Favorite != old.Value.Favorite {
		t.Fatal("preview changed metadata in retained snapshot")
	}
	if _, ok := m.observationPreviews[scope]; !ok {
		t.Fatal("fresh preview rejected")
	}
}

func TestObservationQueuesForcedForegroundReadUntilTransportSettles(t *testing.T) {
	operation, discovery, detail := terminalRefreshFixture(t)
	_ = operation
	binding := selectedOperatorTestContext("a")
	entered := make(chan struct{}, 2)
	release := make(chan struct{})
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding})
		case "/api/operator/v2/services/root":
			reads++
			entered <- struct{}{}
			if reads == 1 {
				<-release
			}
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: detail})
		default:
			w.WriteHeader(404)
		}
	}))
	defer server.Close()
	client, _ := api.NewClient(server.URL, server.Client(), "source-token")
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, selection: 1, request: 1, journey: "detail", service: "root", binding: binding, discovery: &discovery, detail: &detail, focus: 1}
	m.acceptPageSelection(m.ticket())
	now := time.Now()
	command := m.observeVisible(now)
	done := make(chan operatorObserved, 1)
	go func() { done <- command().(operatorObserved) }()
	select {
	case <-entered:
	case <-time.After(time.Second):
		t.Fatal("transport did not start")
	}
	if command = m.refreshScopedRead(); command != nil {
		t.Fatal("F5 started overlapping foreground transport")
	}
	if m.observations[m.observationScope()].Pending == nil {
		t.Fatal("F5 intent lost")
	}
	select {
	case <-entered:
		t.Fatal("overlapping request")
	default:
	}
	close(release)
	var msg operatorObserved
	select {
	case msg = <-done:
	case <-time.After(time.Second):
		t.Fatal("transport did not finish")
	}
	command = m.acceptObservation(msg, now)
	if command == nil || !m.loading {
		t.Fatal("queued refresh did not acquire foreground after settlement")
	}
	loaded := command().(operatorLoaded)
	if loaded.Err != nil {
		t.Fatal(loaded.Err)
	}
	updated, _ := m.Update(loaded)
	m = updated.(operatorModel)
	if reads != 2 || m.detail == nil || m.observations[m.observationScope()].Pending != nil {
		t.Fatal("queued refresh not completed exactly once")
	}
}

type observationTransportFunc func(*http.Request) (*http.Response, error)

func (f observationTransportFunc) RoundTrip(r *http.Request) (*http.Response, error) { return f(r) }
func TestObservationOwnsOneContextForBracketAndReadAndRetiresIt(t *testing.T) {
	_, discovery, detail := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	for _, fail := range []bool{false, true} {
		t.Run(map[bool]string{false: "success", true: "failure"}[fail], func(t *testing.T) {
			var contexts []context.Context
			transport := observationTransportFunc(func(r *http.Request) (*http.Response, error) {
				contexts = append(contexts, r.Context())
				if fail {
					return nil, errors.New("controlled failure")
				}
				var value any
				if strings.HasSuffix(r.URL.Path, "reconciliation-context") {
					value = struct {
						ContractVersion string              `json:"contractVersion"`
						Context         api.OperatorContext `json:"context"`
					}{"service-lasso-durable-reconciliation-context.v1", binding}
				} else {
					value = api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: detail}
				}
				raw, _ := json.Marshal(value)
				return &http.Response{StatusCode: 200, Header: make(http.Header), Body: io.NopCloser(strings.NewReader(string(raw))), Request: r}, nil
			})
			client, _ := api.NewClient("http://127.0.0.1:1", &http.Client{Transport: transport}, "source-token")
			parent, cancel := context.WithCancel(context.Background())
			defer cancel()
			m := operatorModel{ctx: parent, client: client, epoch: 1, journey: "detail", service: "root", binding: binding, discovery: &discovery}
			message := m.observeVisible(time.Now())().(operatorObserved)
			if (message.Loaded.Err != nil) != fail {
				t.Fatal("wrong controlled outcome")
			}
			if len(contexts) == 0 {
				t.Fatal("no actual transport")
			}
			for _, ctx := range contexts {
				if ctx.Err() != context.Canceled {
					t.Fatal("owned observation context survived completion")
				}
			}
			if parent.Err() != nil {
				t.Fatal("observation canceled runtime owner")
			}
		})
	}
}

func TestObservationResourceGateSurvivesCanceledForegroundNavigation(t *testing.T) {
	_, discovery, detail := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	entered := make(chan struct{}, 3)
	release := make(chan struct{})
	started := make(chan struct{})
	var active, maxActive, calls atomic.Int32
	transport := observationTransportFunc(func(r *http.Request) (*http.Response, error) {
		count := active.Add(1)
		defer active.Add(-1)
		for old := maxActive.Load(); count > old; old = maxActive.Load() {
			if maxActive.CompareAndSwap(old, count) {
				break
			}
		}
		call := calls.Add(1)
		entered <- struct{}{}
		if call == 1 {
			close(started)
			<-release
		}
		if r.Context().Err() != nil {
			return nil, r.Context().Err()
		}
		raw, _ := json.Marshal(api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: detail})
		return &http.Response{StatusCode: 200, Header: make(http.Header), Body: io.NopCloser(strings.NewReader(string(raw))), Request: r}, nil
	})
	client, _ := api.NewClient("http://127.0.0.1:1", &http.Client{Transport: transport}, "source-token")
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, journey: "detail", service: "root", binding: binding, discovery: &discovery}
	first := m.load(nil)
	firstDone := make(chan tea.Msg, 1)
	go func() { firstDone <- first() }()
	<-started
	<-entered
	// Navigation retires the old foreground context before it has physically
	// returned. The new same-resource command waits on the existing resource gate.
	m.invalidate()
	second := m.load(nil)
	secondDone := make(chan tea.Msg, 1)
	go func() { secondDone <- second() }()
	select {
	case <-entered:
		t.Fatal("new read overlapped retiring transport")
	case <-time.After(20 * time.Millisecond):
	}
	close(release)
	select {
	case <-firstDone:
	case <-time.After(time.Second):
		t.Fatal("old transport not retired")
	}
	select {
	case msg := <-secondDone:
		if msg.(operatorLoaded).Err != nil {
			t.Fatal("new request failed")
		}
	case <-time.After(time.Second):
		t.Fatal("queued transport did not resume")
	}
	if maxActive.Load() != 1 || calls.Load() != 2 {
		t.Fatalf("transport overlap: max %d calls %d", maxActive.Load(), calls.Load())
	}
}

func TestObservationNavigationCancelsOwnedTransportWithoutDroppingSlot(t *testing.T) {
	_, discovery, _ := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	entered := make(chan struct{})
	var readCtx context.Context
	transport := observationTransportFunc(func(r *http.Request) (*http.Response, error) {
		readCtx = r.Context()
		close(entered)
		<-r.Context().Done()
		return nil, r.Context().Err()
	})
	client, _ := api.NewClient("http://127.0.0.1:1", &http.Client{Transport: transport}, "source-token")
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, journey: "detail", service: "root", binding: binding, discovery: &discovery}
	scope := m.observationScope()
	command := m.observeVisible(time.Now())
	done := make(chan operatorObserved, 1)
	go func() { done <- command().(operatorObserved) }()
	<-entered
	m.invalidate()
	if readCtx.Err() != context.Canceled || !m.observations[scope].InFlight {
		t.Fatal("navigation lost cancellation or released actual request slot early")
	}
	select {
	case msg := <-done:
		m.acceptObservation(msg, time.Now())
	case <-time.After(time.Second):
		t.Fatal("retired transport did not return")
	}
	if m.observations[scope].InFlight {
		t.Fatal("completed canceled request kept its slot")
	}
}

func TestObservationBookkeepingRetiresCompletedInvisibleScopes(t *testing.T) {
	m := monitorFixture(t)
	now := time.Now()
	m.journey = "logs"
	m.service = "root"
	activeScope := m.observationScope()
	active := observationPoll{InFlight: true, Serial: 99}
	m.setObservation(activeScope, active)
	for i := 0; i < 1000; i++ {
		m.logSearch = fmt.Sprintf("search-%d", i)
		scope := m.observationScope()
		m.setObservation(scope, observationPoll{Observed: now})
		m.setObservationPreview(scope, operatorLoaded{Ticket: m.ticket()})
		m.observationGate(scope)
		if len(m.observations) > 3 || len(m.observationPreviews) > 2 || len(m.observationGates) > 3 {
			t.Fatalf("unbounded completed scopes: %d %d %d", len(m.observations), len(m.observationPreviews), len(m.observationGates))
		}
	}
	if !m.observations[activeScope].InFlight {
		t.Fatal("in-flight fence evicted")
	}
}
func TestObservationConfigBackupsUsesOwnSectionAndRead(t *testing.T) {
	_, discovery, _ := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	backups := configHistoryBackupsFixture(false)
	drift := configHistoryDriftFixture()
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var value any
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			value = struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding}
		case "/api/operator/v2/services/demo-api/config/backups":
			reads++
			value = api.OperatorEnvelope[api.OperatorConfigBackups]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: backups}
		case "/api/operator/v2/services/demo-api/config/drift":
			value = api.OperatorEnvelope[api.OperatorConfigDrift]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: drift}
		default:
			t.Errorf("wrong visible section read: %s", r.URL.Path)
			w.WriteHeader(404)
			return
		}
		json.NewEncoder(w).Encode(value)
	}))
	defer server.Close()
	client, _ := api.NewClient(server.URL, server.Client(), "source-token")
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, journey: "config", service: "demo-api", binding: binding, discovery: &discovery, configTab: 1}
	m.acceptPageSelection(m.ticket())
	historyScope := m.observationScope()
	m.configTab = 0
	fieldsScope := m.observationScope()
	m.setObservation(fieldsScope, observationPoll{Observed: time.Now()})
	m.configTab = 1
	if fieldsScope == historyScope || m.observationStatus(time.Now()) == "● live 2s" {
		t.Fatal("field receipt claimed backups live")
	}
	// Existing page selection does not supply a live receipt for a different tab.
	command := m.observeVisible(time.Now())
	if command == nil {
		t.Fatal("visible backups never polled")
	}
	msg := command().(operatorObserved)
	if msg.Loaded.Err != nil {
		t.Fatal(msg.Loaded.Err)
	}
	m.acceptObservation(msg, time.Now())
	if reads != 1 || !m.configHistory.Loaded || len(m.configHistory.Revisions) != 1 || m.config != nil {
		t.Fatal("backups observation read fields or lost history")
	}
	if m.observationStatus(time.Now()) != "● live 2s" {
		t.Fatal("backups missing own live receipt")
	}
}

func TestObservationLogsRetainsStableSelectedRowWhenWindowMoves(t *testing.T) {
	m := logsFollowTestModel()
	m.row = 1
	m.logs.Rows = []api.OperatorLogRow{{RowID: "old"}, {RowID: "selected"}, {RowID: "other"}}
	m.acceptPageSelection(m.ticket())
	now := time.Now()
	scope := m.observationScope()
	p := observationPoll{}
	serial, _ := p.begin(now, 2*time.Second, true, false)
	m.setObservation(scope, p)
	page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorLogRow{{RowID: "selected"}, {RowID: "other"}, {RowID: "new"}}}
	m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: page}}, now)
	if m.row != 0 || m.logs.Rows[m.row].RowID != "selected" || m.followLogs {
		t.Fatal("ordinary observation moved selection to a different log or resumed follow")
	}
}

func TestObservationActionableTablesKeepContractIdentityAcrossRefresh(t *testing.T) {
	now := time.Now()
	tests := []struct {
		name  string
		setup func(*operatorModel)
		data  func() any
		want  string
	}{
		{"inbox", func(m *operatorModel) {
			m.inbox.Rows = []api.OperatorInboxRow{{RowID: "first", Summary: "same"}, {RowID: "selected", Summary: "old text"}}
		}, func() any {
			return api.OperatorPage[api.OperatorInboxRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorInboxRow{{RowID: "selected", Summary: "new status and text"}, {RowID: "first", Summary: "same"}}}
		}, "selected"},
		{"queue", func(m *operatorModel) {
			m.queue.Rows = []api.OperatorQueueRow{{RowID: "first"}, {RowID: "selected", Summary: "before"}}
		}, func() any {
			return api.OperatorPage[api.OperatorQueueRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorQueueRow{{RowID: "selected", Summary: "after"}, {RowID: "first"}}}
		}, "selected"},
		{"instances", func(m *operatorModel) {
			m.instances.Rows = []api.OperatorInstanceRow{{ID: "first", Name: "old first"}, {ID: "selected", Name: "old selected"}}
		}, func() any {
			return api.OperatorPage[api.OperatorInstanceRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorInstanceRow{{ID: "selected", Name: "renamed selected"}, {ID: "first", Name: "renamed first"}}}
		}, "selected"},
		{"catalog", func(m *operatorModel) {
			m.catalog.Rows = []api.OperatorCatalogRow{{RowID: "first"}, {RowID: "selected", DisplayName: "old name"}}
		}, func() any {
			return api.OperatorPage[api.OperatorCatalogRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorCatalogRow{{RowID: "selected", DisplayName: "new name"}, {RowID: "first"}}}
		}, "selected"},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			m := operatorModel{epoch: 1, journey: tc.name, focus: 1, row: 1}
			tc.setup(&m)
			m.acceptPageSelection(m.ticket())
			scope := m.observationScope()
			p := observationPoll{}
			serial, _ := p.begin(now, 15*time.Second, true, false)
			m.setObservation(scope, p)
			m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: tc.data()}}, now)
			if m.row != 0 || m.observationSelectedIdentity() != tc.want {
				t.Fatal("refresh silently retargeted selection or used mutable display text")
			}
		})
	}
}
func TestObservationMissingSelectedIdentityUsesNearestRemainingRow(t *testing.T) {
	m := operatorModel{epoch: 1, journey: "queue", focus: 1, row: 2, queue: operatorPageState[api.OperatorQueueRow]{Rows: []api.OperatorQueueRow{{RowID: "a"}, {RowID: "b"}, {RowID: "removed"}}}}
	m.acceptPageSelection(m.ticket())
	now := time.Now()
	scope := m.observationScope()
	p := observationPoll{}
	serial, _ := p.begin(now, 15*time.Second, true, false)
	m.setObservation(scope, p)
	page := api.OperatorPage[api.OperatorQueueRow]{SnapshotID: "new", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorQueueRow{{RowID: "a"}, {RowID: "b"}}}
	m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: page}}, now)
	if m.row != 1 || m.observationSelectedIdentity() != "b" {
		t.Fatal("missing ID did not fall back to nearest row")
	}
}

func TestObservationUpdatePersistsReadAndRescheduledTimerOwnership(t *testing.T) {
	m, _ := observationDetailFixture(t)
	now := time.Now()
	m.nextObservationTick()
	serial := m.observationTimer
	updated, command := m.Update(operatorObservationTick{Epoch: m.epoch, Serial: serial, At: now})
	m = updated.(operatorModel)
	if command == nil || !m.observationScheduled || m.observationTimer != serial+1 || !m.observations[m.observationScope()].InFlight {
		t.Fatal("Update discarded timer or read ownership")
	}
	batch := command().(tea.BatchMsg)
	var observed operatorObserved
	found := false
	for _, child := range batch {
		msg := child()
		if read, ok := msg.(operatorObserved); ok {
			observed = read
			found = true
			break
		}
	}
	if !found {
		t.Fatal("actual observation command missing")
	}
	updated, _ = m.Update(observed)
	m = updated.(operatorModel)
	if m.observations[m.observationScope()].InFlight || m.observations[m.observationScope()].Observed.IsZero() || m.detail == nil {
		t.Fatal("Update discarded accepted read state")
	}
}

func TestObservationRetainedDraftBytesDoNotPauseNormalVisibleRead(t *testing.T) {
	for _, retired := range []bool{false, true} {
		m, _ := observationDetailFixture(t)
		m.draft = operatorDraft{Dirty: true, Sent: !retired, Retired: retired, Preview: &api.OperatorPreview{}}
		if m.observeVisible(time.Now()) == nil {
			t.Fatal("retained draft custody permanently paused normal browsing")
		}
		m, _ = observationDetailFixture(t)
		m.draft = operatorDraft{Dirty: true, Sent: !retired, Retired: retired, Preview: &api.OperatorPreview{}}
		m.navigationTaskOpen = true
		if m.observeVisible(time.Now()) != nil {
			t.Fatal("visible retained task was not paused")
		}
	}
}

func TestObservationRetiredHiddenReadReleasesScopeBeforeReentry(t *testing.T) {
	m, _ := observationDetailFixture(t)
	now := time.Now()
	scope := m.observationScope()
	command := m.observeVisible(now)
	message := command().(operatorObserved)
	// The view changes before the old read result is delivered. Replacing a
	// hidden completed record must not copy back its old InFlight=true value.
	m.invalidate()
	m.journey = "lifecycle"
	updated, _ := m.Update(message)
	m = updated.(operatorModel)
	if p, ok := m.observations[scope]; ok && p.InFlight {
		t.Fatal("retired hidden result kept a completed request in flight")
	}
	m.journey = "detail"
	if m.load(nil) == nil || !m.loading {
		t.Fatal("re-entered view queued forever behind a completed hidden read")
	}
}

func TestObservationQueuedContinuationKeepsItsOriginalSnapshot(t *testing.T) {
	m := monitorFixture(t)
	now := time.Now()
	cursor := "owned-old-cursor"
	m.services.Next = &cursor
	m.services.Complete = false
	oldSnapshot := m.services.Snapshot
	scope := m.observationScope()
	p := observationPoll{Observed: now.Add(-time.Minute)}
	serial, _ := p.begin(now, 5*time.Second, true, false)
	m.setObservation(scope, p)
	if m.load(&cursor) != nil {
		t.Fatal("continuation overlapped observation")
	}
	fresh := api.OperatorPage[api.OperatorService]{SnapshotID: "fresh-preview", SourceRevision: "fresh-revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorService{m.services.Rows[0]}}
	command := m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: fresh}}}, now)
	if command == nil || m.services.Snapshot != oldSnapshot || m.services.Next == nil || *m.services.Next != cursor || !m.loading {
		t.Fatal("fresh observation replaced the snapshot under queued continuation")
	}
	if preview := m.observationPreviews[scope].Data.(operatorOverviewRead); preview.Page.SnapshotID != "fresh-preview" {
		t.Fatal("independent live preview missing")
	}
}

func TestObservationFollowHonorsFailedScopeDueAndKeepsWarningsAndForce(t *testing.T) {
	m := logsFollowTestModel()
	now := time.Now()
	m.service = "root"
	m.binding = selectedOperatorTestContext("a")
	reads := 0
	page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: "logs", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorLogRow{{RowID: "log-row", ServiceID: "root", RunID: "run", Stream: "stdout", Time: "2026-12-11T00:00:00.000Z", Text: "owned row"}}}
	transport := observationTransportFunc(func(r *http.Request) (*http.Response, error) {
		reads++
		raw, _ := json.Marshal(api.OperatorEnvelope[api.OperatorPage[api.OperatorLogRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: page})
		return &http.Response{StatusCode: 200, Header: make(http.Header), Body: io.NopCloser(strings.NewReader(string(raw))), Request: r}, nil
	})
	m.client, _ = api.NewClient("http://127.0.0.1:1", &http.Client{Transport: transport}, "source-token")
	m.followLogs = true
	m.followEpoch = m.epoch
	m.followService = m.service
	m.followScheduled = true
	m.followTimer = 1
	m.errorText = "Core read unavailable"
	scope := m.observationScope()
	m.setObservation(scope, observationPoll{Observed: now.Add(-12 * time.Second), Failures: 3, Due: now.Add(4 * time.Second)})
	request := m.request
	updated, command := m.acceptFollowTickAt(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer}, now)
	m = updated
	if command == nil || m.request != request || reads != 0 || !m.followScheduled || !m.followLogs || m.errorText == "" {
		t.Fatal("early follow tick dispatched or hid its failure")
	}
	updated, command = m.acceptFollowTickAt(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer}, now.Add(4*time.Second))
	m = updated
	if command == nil || !m.loading || m.request != request+1 {
		t.Fatal("follow did not read after retry deadline")
	}
	batch := command().(tea.BatchMsg)
	var loaded operatorLoaded
	for _, child := range batch {
		if msg, ok := child().(operatorLoaded); ok {
			loaded = msg
			break
		}
	}
	if loaded.Err != nil || reads != 1 {
		t.Fatalf("retry transport: %v reads %d", loaded.Err, reads)
	}
	model, _ := m.Update(loaded)
	m = model.(operatorModel)
	if m.observations[scope].Failures != 0 || m.errorText != "" || !m.followLogs {
		t.Fatal("successful follow read did not recover its own scope")
	}
	if operatorLogsFollowInterval != 2*time.Second {
		t.Fatal("successful follow cadence changed")
	}
	// Toggling changes tail ownership, never error receipts or explicit refresh.
	m.errorText = "retained warning"
	p := m.observations[scope]
	p.Failures = 5
	p.Due = now.Add(15 * time.Second)
	m.setObservation(scope, p)
	m.toggleLogFollow()
	if m.errorText == "" || m.observations[scope].Failures != 5 {
		t.Fatal("stop follow hid read failure")
	}
	m.toggleLogFollow()
	if m.errorText == "" || m.observations[scope].Failures != 5 {
		t.Fatal("resume follow hid read failure")
	}
	if m.refreshScopedRead() == nil || !m.loading {
		t.Fatal("explicit refresh obeyed automatic retry delay")
	}
}

func TestObservationReconnectRetiresFollowFailureScope(t *testing.T) {
	m, _ := observationDetailFixture(t)
	m.journey = "logs"
	m.followLogs = true
	m.followEpoch = m.epoch
	m.followService = m.service
	old := m.observationScope()
	m.setObservation(old, observationPoll{Failures: 5, Due: time.Now().Add(15 * time.Second)})
	epoch := m.epoch
	command := m.applySessionConnection(m.client, "reconnected")
	if command == nil || m.epoch != epoch+1 || m.followLogs || len(m.observations) != 0 || len(m.observationPreviews) != 0 || len(m.observationGates) != 0 || len(m.observationCancels) != 0 {
		t.Fatal("reconnect retained the old follow/failure owner")
	}
	if p := m.observations[m.observationScope()]; p.Failures != 0 {
		t.Fatal("old failure imported into new connection")
	}
}

func TestObservationRetainedDisplayNeverReauthorizesFailedRead(t *testing.T) {
	m, _ := observationDetailFixture(t)
	now := time.Now()
	scope := m.observationScope()
	for _, tc := range []struct {
		name  string
		err   error
		allow bool
	}{{"offline", &api.OperatorError{Stage: "transport"}, true}, {"source", &api.OperatorPublicError{Code: "source_unavailable"}, true}, {"actor changed", &api.OperatorError{Stage: "context"}, false}, {"permission", &api.OperatorPublicError{Code: "permission_denied"}, false}, {"sign-in", &api.OperatorError{Status: 401}, false}} {
		t.Run(tc.name, func(t *testing.T) {
			state := m
			state.setObservation(scope, observationPoll{Observed: now.Add(-time.Minute), RetentionAllowed: true})
			p := state.observations[scope]
			serial, _ := p.begin(now, 2*time.Second, true, false)
			state.setObservation(scope, p)
			state.acceptObservation(operatorObserved{Scope: scope, Ticket: state.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: state.ticket(), Err: tc.err}}, now)
			if state.observationCanRenderRetained() != tc.allow || state.observationDisplayBlocked() == tc.allow || !state.formReadFailed() {
				t.Fatal("stale display weakened admission or retained revoked values")
			}
		})
	}
}
