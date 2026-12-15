package app

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestWorkspaceRejectsForeignAndHiddenReadWithoutChangingLogOwner(t *testing.T) {
	m := serviceDetailsModel(120, 36)
	m.binding = selectedOperatorTestContext("workspace")
	m.acceptPageSelection(m.ticket())
	ticket := m.ticket()
	m.workspace = operatorWorkspace{Ticket: ticket, Service: m.service, InFlight: true}
	msg := operatorWorkspaceLoaded{Ticket: ticket, Service: m.service, Value: operatorWorkspace{Ticket: ticket, Service: m.service, Logs: []api.OperatorLogRow{{RowID: "preview", Text: "preview only"}}}}
	before := m.logs
	m.helpOpen = true
	m.acceptWorkspace(msg)
	if len(m.workspace.Logs) != 0 || len(m.logs.Rows) != len(before.Rows) {
		t.Fatal("hidden preview was published or changed Logs owner")
	}
	m.helpOpen = false
	m.workspace = operatorWorkspace{Ticket: ticket, Service: m.service, InFlight: true}
	m.request++
	m.acceptWorkspace(msg)
	if len(m.workspace.Logs) != 0 {
		t.Fatal("foreign request preview was published")
	}
	bytes, err := json.Marshal(msg)
	if err != nil || strings.Contains(string(bytes), "preview only") {
		t.Fatal("private preview serialized")
	}
}
func TestServiceOverviewShowsReportedFactsAndActionReasons(t *testing.T) {
	m := serviceDetailsModel(120, 36)
	uptime, restarts := int64(9000), int64(2)
	reason := "service_not_running"
	m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.service, Runtime: &api.OperatorStackServiceRuntime{ServiceID: m.service, UptimeMS: &uptime, RestartCount: &restarts}, Logs: []api.OperatorLogRow{{Time: "2026-12-15T00:00:00.000Z", Stream: "stdout", Text: "safe log"}}}
	m.actionAvailability = &operatorActionAvailability{Ticket: m.ticket(), Service: m.service, Generation: m.detail.Summary.Generation, At: time.Now(), Lifecycle: api.OperatorLifecycleAvailability{Availability: api.OperatorAvailability{Supported: true, Available: true}, Capabilities: []api.OperatorCapability{{ID: "service_start", Availability: api.OperatorAvailability{Supported: true, Available: true}}, {ID: "service_stop", Availability: api.OperatorAvailability{Supported: true, ReasonCode: &reason}}}}}

	body := ansi.Strip(strings.Join(m.serviceOverviewPanels(116), "\n"))
	for _, want := range []string{"Status", "Endpoints & dependencies", "Actions", "Recent logs", "S Start · available", "X Stop", "9s", "Restarts", "safe log", "PID/build/isolation: not reported"} {
		if !strings.Contains(body, want) {
			t.Fatalf("missing %q", want)
		}
	}
	m.workspace.Ticket.Request++
	if strings.Contains(strings.Join(m.serviceOverviewPanels(116), "\n"), "safe log") {
		t.Fatal("foreign preview leaked into Overview")
	}
}
func TestWorkspaceNormalOverviewScrollAndResize(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	for _, size := range [][2]int{{80, 24}, {100, 18}, {100, 24}, {120, 36}, {140, 40}} {
		m.width, m.height = size[0], size[1]
		for _, row := range []int{0, 5, 12, 16} {
			m.row = row
			view := ansi.Strip(m.View())
			lines := strings.Split(view, "\n")
			if len(lines) != size[1] {
				t.Fatalf("height %d at %v", len(lines), size)
			}
			for _, line := range lines {
				if ansi.StringWidth(line) != size[0] {
					t.Fatalf("width at %v: %q", size, line)
				}
			}
		}
	}
	m.width, m.height = 80, 24
	now := time.Now()
	m.observationClock = func() time.Time { return now }
	summary := m.workspaceSummary()
	m.workspace = operatorWorkspace{Serial: m.workspaceSequence, Ticket: m.ticket(), Service: m.service, Receipt: now, Definition: summary.DefinitionRevision, Generation: summary.Generation, ModelEpoch: summary.ModelEpoch, LogsLoaded: true, Logs: []api.OperatorLogRow{{Text: "final recent record"}}}
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m.width, m.height = size[0], size[1]
		physical := m.serviceOverviewPanels(m.width - 4)
		if len(m.rowLines()) != len(physical) {
			t.Fatal("semantic navigation extent differs from visual Overview")
		}
		m.row = 0
		n, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnd})
		m = n.(operatorModel)
		if m.row != len(physical)-1 || !strings.Contains(ansi.Strip(m.View()), "final recent record") {
			t.Fatal("End cannot reach final admitted log")
		}
		n, _ = m.Update(tea.KeyMsg{Type: tea.KeyDown})
		m = n.(operatorModel)
		if m.row != len(physical)-1 {
			t.Fatal("Down exceeded visual extent")
		}
		n, _ = m.Update(tea.KeyMsg{Type: tea.KeyHome})
		m = n.(operatorModel)
		if m.row != 0 || !strings.Contains(ansi.Strip(m.View()), "Status") {
			t.Fatal("Home did not restore first status row")
		}
	}

}
func TestWorkspaceTimerDoesNotIssueReadsAtHiddenScope(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.service, Due: time.Now()}
	ticket := m.ticket()
	m.helpOpen = true
	updated, cmd := m.Update(operatorWorkspaceTick{Ticket: ticket, Service: m.service})
	if cmd != nil || updated.(operatorModel).workspace.InFlight {
		t.Fatal("hidden view issued a read")
	}
	_, cmd = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("1")})
	if cmd != nil {
		t.Fatal("disabled L1 digit issued a preview read")
	}
}

func TestWorkspaceDockUsesCombinedScopedReadWithoutTouchingLogsCursor(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.stackLogsDock = true
	m.binding = selectedOperatorTestContext("a")
	m.discovery = &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{ID: "read_logs", Availability: api.OperatorAvailability{Supported: true, Available: true}}}}
	m.acceptPageSelection(m.ticket())
	service := m.overviewServices()[m.row].ServiceID
	logs := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != "GET" {
			t.Error("workspace performed a write")
		}
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", m.binding})
		case "/api/operator/v2/services/" + service + "/logs":
			logs++
			if r.URL.Query().Get("stream") != "combined" || r.URL.Query().Get("cursor") != "" || r.URL.Query().Get("search") != "" {
				t.Error("dock changed log scope")
			}
			rows := []api.OperatorLogRow{}
			for _, id := range []string{"one", "two", "three", "four"} {
				rows = append(rows, api.OperatorLogRow{RowID: id, ServiceID: service, RunID: "run", Stream: "stdout", Time: "2026-12-15T00:00:00.000Z", Text: id})
			}
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorLogRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T00:00:00.000Z", Data: api.OperatorPage[api.OperatorLogRow]{SnapshotID: "snapshot", SourceRevision: "source", ExpiresAt: "2099-12-15T00:00:00.000Z", Rows: rows}})
		default:
			t.Errorf("unexpected workspace read %s", r.URL.Path)
			w.WriteHeader(404)
		}
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "fixture-only")
	if err != nil {
		t.Fatal(err)
	}
	m.client = client
	before := m.logs
	cmd := m.refreshWorkspace(time.Now())
	if cmd == nil {
		t.Fatal("dock did not read")
	}
	msg := cmd().(operatorWorkspaceLoaded)
	if msg.Err != nil {
		t.Fatal(msg.Err)
	}
	m.acceptWorkspace(msg)
	if logs != 1 || len(m.workspace.Logs) != 3 || m.workspace.Logs[0].Text != "two" || m.logs.Snapshot != before.Snapshot {
		t.Fatal("dock did not admit exactly newest3 or changed full Logs owner")
	}
}

func TestStackWorkspaceFavoriteGlyphRequiresAdmittedMetadata(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 140, 40
	m.acceptPageSelection(m.ticket())
	service := m.overviewServices()[m.row]
	favorite := true
	revision := "revision"
	m.acceptMetadata(operatorMetaObservation{Key: operatorMetaKey{m.epoch, m.binding, service.ServiceID, service.Generation}, Ticket: m.ticket(), Value: api.OperatorMeta{ServiceID: service.ServiceID, SourceRevision: &revision, Favorite: &favorite, Availability: api.OperatorAvailability{Supported: true, Available: true}}})
	if !strings.Contains(ansi.Strip(m.View()), "★ "+service.ServiceID) {
		t.Fatal("admitted favorite missing")
	}
	m.acceptMetadata(operatorMetaObservation{Key: operatorMetaKey{m.epoch, m.binding, service.ServiceID, service.Generation}, Err: &api.OperatorPublicError{Code: "permission_denied"}})
	if strings.Contains(ansi.Strip(m.View()), "★ "+service.ServiceID) {
		t.Fatal("denied metadata retained a favorite glyph")
	}
}

func TestStackLatencyMiniHandlesFullAdmittedIntegerRange(t *testing.T) {
	checks := stackServiceChecks{observation: api.OperatorServiceChecks{Samples: []api.OperatorCheckSample{{DurationMS: 0}, {DurationMS: math.MaxInt64}}}}
	if got := stackLatencyMini(checks, "", 2); got != "▁█" {
		t.Fatalf("unexpected bounded trend %q", got)
	}
	if got := stackLatencyMini(checks, "Access denied", 2); got != "··" {
		t.Fatal("denied check samples were rendered")
	}
}

func TestWorkspaceCommonHeaderRetainsOnlyMatchingFreshRuntimeFacts(t *testing.T) {
	m := serviceDetailsModel(120, 36)
	m.binding = selectedOperatorTestContext("a")
	now := time.Date(2026, 12, 15, 0, 0, 0, 0, time.UTC)
	m.observationClock = func() time.Time { return now }
	uptime, restarts := int64(9000), int64(2)
	m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.service, Receipt: now, Runtime: &api.OperatorStackServiceRuntime{UptimeMS: &uptime, RestartCount: &restarts}}
	for _, journey := range []string{"detail", "logs", "config", "setup", "lifecycle", "updates", "recovery"} {
		m.journey = journey
		header := strings.Join(m.workspaceServiceHeader(m.detail.Summary, 116), "\n")
		if !strings.Contains(header, "uptime 9s · restarts 2") {
			t.Fatalf("common header lost reported facts on %s", journey)
		}
	}
	for _, change := range []string{"actor", "connection", "generation", "age"} {
		candidate := m
		summary := m.detail.Summary
		switch change {
		case "actor":
			candidate.binding = selectedOperatorTestContext("b")
		case "connection":
			candidate.epoch++
		case "generation":
			summary.Generation = "replacement"
		case "age":
			candidate.observationClock = func() time.Time { return now.Add(16 * time.Second) }
		}
		if strings.Contains(strings.Join(candidate.workspaceServiceHeader(summary, 116), "\n"), "uptime 9s") {
			t.Fatalf("header borrowed %s facts", change)
		}
	}
}

func TestStackWorkspaceKeysStayAtTheirLevelAndRestoreSelection(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 120, 36
	m.acceptPageSelection(m.ticket())
	start := m.row
	press := func(k tea.KeyMsg) { next, _ := m.Update(k); m = next.(operatorModel) }
	press(tea.KeyMsg{Type: tea.KeyTab})
	if m.stackPane != 1 || m.stackLogsDock || m.row != start || m.navigationLevel() != 1 {
		t.Fatal("Tab left its Stack pane scope")
	}
	press(tea.KeyMsg{Type: tea.KeyTab})
	if m.stackPane != 2 || !m.stackLogsDock || m.row != start {
		t.Fatal("Tab did not reveal the selected service dock")
	}
	press(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("z")})
	if !m.stackZoom || !strings.Contains(ansi.Strip(m.View()), "zoomed") {
		t.Fatal("zoom did not affect current pane")
	}
	press(tea.KeyMsg{Type: tea.KeyShiftTab})
	if m.stackPane != 1 || m.stackLogsDock || !m.stackZoom {
		t.Fatal("reverse pane cycle lost focus state")
	}
	press(tea.KeyMsg{Type: tea.KeyShiftTab})
	if m.stackPane != 0 || m.row != start {
		t.Fatal("pane cycle changed service selection")
	}
	m = serviceDetailsModel(120, 36)
	m.stackPane = 2
	for _, key := range []tea.KeyMsg{{Type: tea.KeyTab}, {Type: tea.KeyShiftTab}, {Type: tea.KeyRunes, Runes: []rune("z")}} {
		next, _ := m.Update(key)
		current := next.(operatorModel)
		if current.stackPane != 2 || current.stackZoom || current.navigationLevel() != 2 {
			t.Fatal("Stack pane key escaped L2")
		}
	}
	m.navigationInspection = "Owned L3 inspection"
	for _, key := range []tea.KeyMsg{{Type: tea.KeyTab}, {Type: tea.KeyRunes, Runes: []rune("z")}} {
		next, _ := m.Update(key)
		current := next.(operatorModel)
		if current.stackPane != 2 || current.stackZoom || current.navigationLevel() != 3 {
			t.Fatal("Stack pane key escaped L3")
		}
	}
}

func TestWorkspaceResizeSweepPreservesPaneAndRecoveryFooter(t *testing.T) {
	for _, width := range []int{60, 80, 100, 120, 140, 220} {
		for _, height := range []int{20, 24, 36, 60} {
			for pane := 0; pane < 3; pane++ {
				m := stackFixture()
				m.width, m.height = width, height
				m.stackPane = pane
				m.stackLogsDock = pane == 2
				for _, zoom := range []bool{false, true} {
					m.stackZoom = zoom
					view := ansi.Strip(m.View())
					lines := strings.Split(view, "\n")
					if len(lines) != height {
						t.Fatalf("height at %dx%d pane%d", width, height, pane)
					}
					for _, line := range lines {
						if ansi.StringWidth(line) != width {
							t.Fatalf("width at %dx%d pane%d", width, height, pane)
						}
					}
					if !strings.Contains(lines[len(lines)-1], "Ctrl+C") || m.stackPane != pane || m.stackZoom != zoom {
						t.Fatal("resize lost recovery keys or pane state")
					}
				}
			}
		}
	}
}

func TestWorkspaceHeaderUpdatesInConfigAndLogsWithoutExtraLogReads(t *testing.T) {
	for _, journey := range []string{"config", "logs"} {
		t.Run(journey, func(t *testing.T) {
			_, discovery, detail := terminalRefreshFixture(t)
			detail.Summary.DisplayName = "Workspace Header Service"
			detail.Summary.Description = "Owned header observation"
			detail.Summary.Running = "yes"
			detail.Summary.HealthStatus = "healthy"
			binding := selectedOperatorTestContext("a")
			now := time.Date(2026, 12, 15, 0, 0, 0, 0, time.UTC)
			current := detail
			denied := false
			requests := 0
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.Method != "GET" {
					t.Error("header performed a mutation")
				}
				switch r.URL.Path {
				case "/api/operator/v2/reconciliation-context":
					json.NewEncoder(w).Encode(struct {
						ContractVersion string              `json:"contractVersion"`
						Context         api.OperatorContext `json:"context"`
					}{"service-lasso-durable-reconciliation-context.v1", binding})
				case "/api/operator/v2/services/root":
					requests++
					if denied {
						w.WriteHeader(http.StatusForbidden)
						json.NewEncoder(w).Encode(map[string]any{"contractVersion": api.OperatorContract, "requestId": "header-request", "error": map[string]any{"code": "permission_denied", "messageKey": "operator.error.permission_denied", "retryability": "never", "fieldErrors": []any{}}})
						return
					}
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "header-request", GeneratedAt: "2026-12-15T00:00:00.000Z", Data: current})
				default:
					t.Errorf("header requested an unrelated resource %s", r.URL.Path)
					w.WriteHeader(404)
				}
			}))
			defer server.Close()
			client, err := api.NewClient(server.URL, server.Client(), "fixture-only")
			if err != nil {
				t.Fatal(err)
			}
			m := operatorModel{ctx: context.Background(), client: client, discovery: &discovery, binding: binding, journey: "detail", service: "root", detail: &detail, focus: 1, width: 120, height: 36, observationClock: func() time.Time { return now }}
			m.acceptPageSelection(m.ticket())
			m.journey = journey
			m.acceptPageSelection(m.ticket())
			read := func() {
				command := m.refreshWorkspace(now)
				if command == nil {
					t.Fatal("header did not schedule")
				}
				if journey == "logs" {
					m.request++
					if m.refreshWorkspace(now.Add(3*time.Second)) != nil {
						t.Fatal("primary follow allowed overlapping header transport")
					}
				}
				msg := command().(operatorWorkspaceLoaded)
				if !msg.Value.HeaderOnly {
					t.Fatal("non-Overview view borrowed full companion reads")
				}
				m.acceptWorkspace(msg)
			}
			read()
			if header := strings.Join(m.serviceHeader(116), "\n"); !strings.Contains(header, "● RUNNING · healthy") {
				t.Fatal("initial admitted header absent")
			}
			now = now.Add(3 * time.Second)
			current.Summary.Running = "no"
			current.Summary.Generation = "replacement-generation"
			read()
			header := strings.Join(m.serviceHeader(116), "\n")
			if !strings.Contains(header, "■ STOPPED") || strings.Contains(header, "● RUNNING") || m.detail.Summary.Running != "yes" {
				t.Fatal("header failed to observe a changed generation independently")
			}
			denied = true
			now = now.Add(3 * time.Second)
			read()
			header = strings.Join(m.serviceHeader(116), "\n")
			for _, private := range []string{"Workspace Header Service", "Owned header observation", "healthy", "■ STOPPED"} {
				if strings.Contains(header, private) {
					t.Fatalf("denied header retained %q", private)
				}
			}
			if !strings.Contains(header, "Header ·") || requests != 3 {
				t.Fatal("header refusal was hidden or unrelated reads issued")
			}
			m.service = "other"
			if header = strings.Join(m.serviceHeader(116), "\n"); strings.Contains(header, "Workspace Header Service") || strings.Contains(header, "Owned header observation") {
				t.Fatal("switched service inherited prior header")
			}
		})
	}
}

func TestWorkspaceHeaderSerialRetiresExplicitRefreshHiddenAndOldReplies(t *testing.T) {
	for _, transition := range []string{"refresh", "help", "palette", "task"} {
		t.Run(transition, func(t *testing.T) {
			_, discovery, detail := terminalRefreshFixture(t)
			m := operatorModel{ctx: context.Background(), discovery: &discovery, binding: selectedOperatorTestContext("a"), journey: "config", service: "root", focus: 1, width: 120, height: 36, detail: &detail}
			m.acceptPageSelection(m.ticket())
			hold := func(label string) operatorWorkspaceLoaded {
				m.workspaceSequence++
				ticket := m.ticket()
				value := detail
				value.Summary.DisplayName = label
				m.workspace = operatorWorkspace{Serial: m.workspaceSequence, Ticket: ticket, Service: m.service, HeaderOnly: true, InFlight: true}
				return operatorWorkspaceLoaded{Serial: m.workspaceSequence, Ticket: ticket, Service: m.service, Value: operatorWorkspace{HeaderOnly: true, Header: &value, Ticket: ticket, Service: m.service}}
			}
			old := hold("Held old header")
			selection, request := m.selection, m.request
			switch transition {
			case "refresh":
				m.refreshScopedRead()
				if m.cancel != nil {
					defer m.cancel()
				}
				m.selection, m.request = selection, request
				m.loading = false
				m.acceptPageSelection(m.ticket())
			case "help", "palette", "task":
				key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("?")}
				if transition == "palette" {
					key = tea.KeyMsg{Type: tea.KeyCtrlK}
				}
				if transition == "task" {
					m.navigationInspection = "Owned task"
					m.retireHiddenWorkspaceRead()
					m.navigationInspection = ""
				} else {
					next, _ := m.Update(key)
					m = next.(operatorModel)
					next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
					m = next.(operatorModel)
				}
			}
			if m.workspaceSequence == old.Serial {
				t.Fatal("transition did not retire the pending header")
			}
			m.acceptWorkspace(old)
			if strings.Contains(strings.Join(m.serviceHeader(116), "\n"), "Held old header") {
				t.Fatal("retired header was published after returning")
			}
			latest := hold("Latest header")
			if !m.acceptWorkspace(latest) || !strings.Contains(strings.Join(m.serviceHeader(116), "\n"), "Latest header") {
				t.Fatal("new header was not admitted")
			}
			if m.acceptWorkspace(old) || !strings.Contains(strings.Join(m.serviceHeader(116), "\n"), "Latest header") {
				t.Fatal("late duplicate replaced newer header")
			}
		})
	}
}

func TestWorkspaceHeaderGenerationTargetsOnlyFreshReadPrefetch(t *testing.T) {
	_, _, detail := terminalRefreshFixture(t)
	m := operatorModel{binding: selectedOperatorTestContext("a"), service: "root", journey: "config", detail: &detail}
	m.acceptPageSelection(m.ticket())
	now := time.Date(2026, 12, 15, 0, 0, 0, 0, time.UTC)
	m.observationClock = func() time.Time { return now }
	updated := detail
	updated.Summary.Generation = "new-generation"
	m.workspace = operatorWorkspace{HeaderOnly: true, Header: &updated, Ticket: m.ticket(), Service: m.service, Receipt: now}
	service, generation := m.focusedActionService()
	if service != "root" || generation != "new-generation" || m.detail.Summary.Generation == generation || m.draft.Dirty {
		t.Fatal("fresh header did not supply a read-only prefetch target")
	}
	m.actionAvailability = &operatorActionAvailability{Ticket: m.ticket(), Service: m.service, Generation: detail.Summary.Generation, At: now}
	if m.cachedServiceActions(service, generation) != nil {
		t.Fatal("header generation reauthorized a prior availability receipt")
	}
	for _, change := range []string{"expired", "future", "actor", "wrong-service"} {
		copy := m
		switch change {
		case "expired":
			copy.observationClock = func() time.Time { return now.Add(3 * time.Second) }
		case "future":
			copy.observationClock = func() time.Time { return now.Add(-time.Second) }
		case "actor":
			copy.binding = selectedOperatorTestContext("b")
		case "wrong-service":
			copy.service = "other"
		}
		_, candidate := copy.focusedActionService()
		if candidate == "new-generation" {
			t.Fatalf("prefetch reused %s header", change)
		}
	}
	m.workspace = operatorWorkspace{}
	m.service = "other"
	m.actionAvailability = nil
	if service, generation = m.focusedActionService(); service != "" || generation != "" {
		t.Fatal("prefetch borrowed a different service Detail generation")
	}
}

func TestWorkspaceHiddenTransitionCancelsOnlyItsOwnedTransport(t *testing.T) {
	_, discovery, detail := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	requests := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { requests++; w.WriteHeader(500) }))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "fixture-only")
	if err != nil {
		t.Fatal(err)
	}
	primaryCancelled := false
	m := operatorModel{ctx: context.Background(), client: client, discovery: &discovery, binding: binding, journey: "config", service: "root", detail: &detail, cancel: func() { primaryCancelled = true }}
	m.acceptPageSelection(m.ticket())
	command := m.refreshWorkspace(time.Now())
	if command == nil || m.workspaceCancel == nil {
		t.Fatal("header context was not owned")
	}
	updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("?")})
	m = updated.(operatorModel)
	message := command().(operatorWorkspaceLoaded)
	if message.Err == nil || requests != 0 || primaryCancelled {
		t.Fatal("hidden header used a source or cancelled the primary reader")
	}
	updated, next := m.Update(message)
	m = updated.(operatorModel)
	if next != nil || m.workspace.InFlight || m.workspaceCancel != nil || len(m.receivedFailures) != 1 || m.receivedFailures[0].Err != message.Err {
		t.Fatal("retired header did not close its slot and retain the original failure")
	}
}

func TestWorkspaceOverviewUsesPlanGroupingAndCompactReflow(t *testing.T) {
	m := serviceDetailsModel(120, 36)
	wide := m.serviceOverviewPanels(116)
	first := ansi.Strip(wide[0])
	for _, title := range []string{"Status", "Endpoints & dependencies", "Actions"} {
		if !strings.Contains(first, title) {
			t.Fatalf("standard summary grouping missing %s", title)
		}
	}
	logRow := -1
	for i, row := range wide {
		if strings.Contains(ansi.Strip(row), "Recent logs") {
			logRow = i
		}
	}
	if logRow <= 0 || ansi.StringWidth(wide[logRow]) != 116 {
		t.Fatal("Recent logs must be separate full-width standard row")
	}
	compact := m.serviceOverviewPanels(76)
	titles := []string{}
	for _, row := range compact {
		plain := ansi.Strip(row)
		for _, title := range []string{"Status", "Endpoints & dependencies", "Actions", "Recent logs"} {
			if strings.HasPrefix(plain, "╭ "+title) {
				titles = append(titles, title)
			}
		}
	}
	if strings.Join(titles, "|") != "Status|Endpoints & dependencies|Actions|Recent logs" {
		t.Fatalf("compact groups not stacked: %v", titles)
	}
	if !strings.Contains(strings.Join(m.serviceHeader(76), "\n"), "version unavailable") {
		t.Fatal("targeted version contract gap hidden")
	}
}

func TestStackDockNewestAdmittedRowsFitVisibleCapacity(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {100, 18}, {100, 24}, {120, 36}, {140, 40}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			m := stackFixture()
			m.width, m.height = size[0], size[1]
			m.stackLogsDock, m.stackPane = true, 2
			now := time.Now()
			m.observationClock = func() time.Time { return now }
			m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.workspaceService(), Receipt: now, LogsLoaded: true, Logs: []api.OperatorLogRow{{Text: "Server ready"}, {Text: "Request failed"}, {Text: "Request recovered"}}}
			summary := m.workspaceSummary()
			m.workspace.Definition, m.workspace.Generation, m.workspace.ModelEpoch = summary.DefinitionRevision, summary.Generation, summary.ModelEpoch
			view := ansi.Strip(m.View())
			if !strings.Contains(view, "Request recovered") {
				t.Fatalf("latest admitted line hidden:\n%s", view)
			}
			if size[0] < 100 || size == [2]int{100, 24} {
				if strings.Contains(view, "Server ready") || strings.Contains(view, "Request failed") {
					t.Fatal("compact dock did not retain newest single row")
				}
			} else if !(strings.Index(view, "Server ready") < strings.Index(view, "Request failed") && strings.Index(view, "Request failed") < strings.Index(view, "Request recovered")) || !strings.Contains(view, "Server ready") {
				t.Fatalf("wide dock lost chronological capacity:\n%s", view)
			}
			for _, state := range []struct {
				loaded, inflight bool
				want             string
			}{{true, false, "No logs yet"}, {false, true, "Loading recent logs"}, {false, false, "Not reported"}} {
				m.workspace.Logs = nil
				m.workspace.LogsLoaded = state.loaded
				m.workspace.InFlight = state.inflight
				if got := ansi.Strip(strings.Join(m.stackDockRows(76, 3), "\n")); !strings.Contains(got, state.want) {
					t.Fatalf("missing %q: %s", state.want, got)
				}
			}
		})
	}
}
