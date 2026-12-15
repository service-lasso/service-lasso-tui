package app

import (
	"context"
	"encoding/json"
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
	m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.service, Runtime: &api.OperatorStackServiceRuntime{ServiceID: m.service, UptimeMS: &uptime, RestartCount: &restarts}, Lifecycle: &api.OperatorLifecycleAvailability{Availability: api.OperatorAvailability{Supported: true, Available: true}, Capabilities: []api.OperatorCapability{{ID: "service_start", Availability: api.OperatorAvailability{Supported: true, Available: true}}, {ID: "service_stop", Availability: api.OperatorAvailability{Supported: true, ReasonCode: &reason}}}}, Logs: []api.OperatorLogRow{{Time: "2026-12-15T00:00:00.000Z", Stream: "stdout", Text: "safe log"}}}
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
	for _, size := range [][2]int{{80, 24}, {120, 36}, {140, 40}} {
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
	m.row = 12
	if view := ansi.Strip(m.View()); !strings.Contains(view, "Actions") || !strings.Contains(view, "Recent logs") {
		t.Fatal("overview blocks cannot be reached at compact size")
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
	for _, journey := range []string{"logs", "config", "setup", "lifecycle"} {
		m.journey, m.service = journey, service
		m.acceptPageSelection(m.ticket())
		if m.workspaceService() != "" || m.refreshWorkspace(time.Now()) != nil {
			t.Fatalf("hidden overview issued companion read from %s", journey)
		}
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
