package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestStackHealthChartsTrackSelectedServiceAcrossSizes(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := stackFixture()
	observed := time.Now().UTC().Truncate(time.Millisecond)
	timestamp := func(minute int) string {
		return observed.Add(time.Duration(minute) * time.Minute).Format("2006-01-02T15:04:05.000Z")
	}
	read := operatorChecksLoaded{
		ticket: m.ticket(), receipt: time.Now(), ids: []string{"demo-api", "demo-web"},
		frame: api.OperatorCheckFrame{
			ObservedAt: timestamp(0), WindowSeconds: 900,
			Rows: []api.OperatorServiceChecks{
				{ServiceID: "demo-api", State: "configured", Samples: []api.OperatorCheckSample{
					{At: timestamp(-14), Passed: true, DurationMS: 43},
					{At: timestamp(-4), Passed: true, DurationMS: 231},
					{At: timestamp(-3), Passed: false, DurationMS: 125},
				}},
				{ServiceID: "demo-web", State: "not_configured", Samples: []api.OperatorCheckSample{}},
			},
		},
	}
	updated, _ := m.Update(read)
	m = updated.(operatorModel)
	for _, size := range [][2]int{{60, 18}, {80, 24}, {100, 28}, {112, 33}, {120, 32}, {160, 45}, {200, 20}} {
		m.width, m.height = size[0], size[1]
		view := ansi.Strip(m.View())
		for _, want := range []string{"Stack › Services", "demo-api", "Inspector · demo-api", "✕ failing", "▲ 1 needs attention", "? help"} {
			if !strings.Contains(view, want) {
				t.Fatalf("lost selected health data %q at %v\n%s", want, size, view)
			}
		}
		for _, noise := range []string{"125 ms", "15M CHECKS", "RUN UPTIME", "Unavailable", "N/R", "Pending", "not reported", "unknown"} {
			if strings.Contains(view, noise) {
				t.Fatalf("noise %q remained at %v\n%s", noise, size, view)
			}
		}
		if m.width >= 180 && (!strings.Contains(view, "CHECK") || !strings.Contains(view, "fail")) {
			t.Fatalf("wide table lost observed check column at %v\n%s", size, view)
		}
		rows := strings.Split(view, "\n")
		if len(rows) != m.height || !strings.Contains(rows[len(rows)-1], "? help") {
			t.Fatalf("bad layout height or footer at %v\n%s", size, view)
		}
		for _, row := range rows {
			if ansi.StringWidth(row) > m.width {
				t.Fatalf("row clipped at %v: %q", size, row)
			}
		}
	}
	m.width, m.height = 112, 33
	updated, _ = m.Update(tea.KeyMsg{Type: tea.KeyDown})
	m = updated.(operatorModel)
	if view := ansi.Strip(m.View()); !strings.Contains(view, "Inspector · demo-web") || !strings.Contains(view, "■ stopped") || strings.Contains(view, "125 ms") || strings.Contains(view, "No HTTP check") {
		t.Fatalf("check state followed the row index instead of selected service\n%s", view)
	}
	m.row = 0
	read.receipt = time.Now().Add(-time.Minute)
	m.acceptStackChecks(read)
	if view := ansi.Strip(m.View()); strings.Contains(view, "▲ 1 needs attention") || strings.Contains(view, "125 ms") || strings.Contains(view, "Stale") {
		t.Fatalf("old check samples were rendered as current\n%s", view)
	}
	m.overviewPaused = true
	if view := ansi.Strip(m.View()); !strings.Contains(view, "▲ 1 needs attention") || !strings.Contains(view, "✕ failing") {
		t.Fatalf("paused current page lost its observation\n%s", view)
	}
	m.overviewPaused = false
	m.request++
	read.receipt = time.Now()
	m.acceptStackChecks(read)
	if view := ansi.Strip(m.View()); strings.Contains(view, "▲ 1 needs attention") || strings.Contains(view, "125 ms") {
		t.Fatal("old ticket restored check data")
	}
}
func TestStackHTTPFailureAttentionIsBoundAndDoesNotPromoteAggregateHealth(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 112, 33
	m.services.Rows[0].Running = "yes"
	m.services.Rows[0].HealthStatus = "unknown"
	m.services.Rows[1].Running = "no"
	m.services.Rows[1].HealthStatus = "unknown"
	now := time.Now().UTC()
	stamp := now.Format("2006-01-02T15:04:05.000Z")
	samples := []api.OperatorCheckSample{{At: stamp, Passed: false, DurationMS: 184}}
	m.acceptStackChecks(operatorChecksLoaded{
		ticket: m.ticket(), receipt: now, ids: []string{"demo-api", "demo-web"},
		frame: api.OperatorCheckFrame{ObservedAt: stamp, WindowSeconds: 900, Rows: []api.OperatorServiceChecks{
			{ServiceID: "demo-api", State: "configured", Samples: samples},
			{ServiceID: "demo-web", State: "configured", Samples: samples},
		}},
	})
	view := ansi.Strip(m.View())
	for _, phrase := range []string{"2 services", "2 failing", "✕ failing", "▲ 2 needs attention", "demo-api HTTP check failed", "? help"} {
		if !strings.Contains(view, phrase) {
			t.Fatalf("missing %q in Stack view\n%s", phrase, view)
		}
	}
	if strings.Contains(view, "Healthy") || strings.Contains(view, "healthy") {
		t.Fatal("probe lost observed failure with unknown intent or promoted aggregate health")
	}
}
func TestStackOptionalChecksReadDoesNotFailOverview(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 112, 33
	m.ctx = context.Background()
	m.binding = selectedOperatorTestContext("a")
	page := api.OperatorPage[api.OperatorService]{
		SnapshotID: "snapshot-checks", SourceRevision: "list-revision", ExpiresAt: "2099-10-08T00:00:00.000Z",
		Rows: m.services.Rows,
	}
	checkReads, runtimeReads := 0, 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(map[string]any{
				"contractVersion": "service-lasso-durable-reconciliation-context.v1",
				"context":         m.binding,
			})
		case "/api/operator/v2/health-check-samples":
			checkReads++
			ids := r.URL.Query()["serviceId"]
			if len(ids) != 2 || ids[0] != "demo-api" || ids[1] != "demo-web" {
				t.Errorf("optional read crossed admitted page: %v", ids)
			}
			w.WriteHeader(http.StatusNotFound)
		case "/api/operator/v2/stack-runtime":
			runtimeReads++
			w.WriteHeader(http.StatusNotFound)
		default:
			t.Errorf("unexpected route %s", r.URL.Path)
			w.WriteHeader(http.StatusBadRequest)
		}
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "fixture-token")
	if err != nil {
		t.Fatal(err)
	}
	m.client = client
	updated, side := m.Update(operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: page}})
	current := updated.(operatorModel)
	if checkReads != 0 || runtimeReads != 0 || side == nil || !current.pageSelectionCurrent() || current.services.Snapshot != page.SnapshotID {
		t.Fatal("overview publication waited for or skipped the optional check read")
	}
	if view := ansi.Strip(current.View()); !strings.Contains(view, "Inspector · demo-api") || !strings.Contains(view, "■ stopped") || strings.Contains(view, "Pending") || strings.Contains(view, "Unavailable") || strings.Contains(view, "unknown") {
		t.Fatalf("optional pending check polluted or hid the overview\n%s", view)
	}
	batch, ok := side().(tea.BatchMsg)
	if !ok || len(batch) != 2 {
		t.Fatal("optional reads are not independently scheduled")
	}
	for _, read := range batch {
		updated, _ = current.Update(read())
		current = updated.(operatorModel)
	}
	if checkReads != 1 || runtimeReads != 1 {
		t.Fatalf("expected one batched read per source, got %d health and %d runtime", checkReads, runtimeReads)
	}
	if view := ansi.Strip(current.View()); !strings.Contains(view, "Inspector · demo-api") || !strings.Contains(view, "■ stopped") || strings.Contains(view, "Unavailable") || strings.Contains(view, "unknown") || current.errorText != "" {
		t.Fatalf("older Core check route failed overview\n%s", view)
	}
}

func TestStackEmptyChecksKeepGraphicsAcrossSizes(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	for _, state := range []string{"not_configured", "configured", "Pending", "Stale", "Unavailable", "Access denied", "Read failed"} {
		t.Run(state, func(t *testing.T) {
			for _, size := range [][2]int{{60, 18}, {80, 24}, {100, 28}, {112, 33}, {120, 32}, {160, 45}, {200, 20}} {
				m := stackFixture()
				m.width, m.height = size[0], size[1]
				now := time.Now().UTC()
				check := stackServiceChecks{observation: api.OperatorServiceChecks{State: state}, receipt: now}
				service := m.services.Rows[0]
				check.revision, check.generation, check.modelEpoch = service.DefinitionRevision, service.Generation, service.ModelEpoch
				if state != "configured" && state != "not_configured" {
					check.status = state
				}
				m.stackChecks = map[string]stackServiceChecks{service.ServiceID: check}
				_, status := m.stackCheckFor(service, now)
				view := ansi.Strip(m.View())
				if !strings.Contains(view, "Inspector · demo-api") || !strings.Contains(view, "■ stopped") || !strings.Contains(view, "Stack › Services") {
					t.Fatalf("missing state at %s %v\n%s", state, size, view)
				}
				for _, noise := range []string{"Latest 0 ms", "0 ms · pass", "Pending", "Unavailable", "unknown", "N/R", "not reported"} {
					if strings.Contains(view, noise) {
						t.Fatalf("fabricated or noisy %q for %s at %v\n%s", noise, state, size, view)
					}
				}
				rows := strings.Split(view, "\n")
				if len(rows) != size[1] {
					t.Fatalf("height %d at %v", len(rows), size)
				}
				for _, row := range rows {
					if ansi.StringWidth(row) > size[0] {
						t.Fatalf("overflow at %v: %q", size, row)
					}
				}
				strip := stackCheckStrip(check, status, operatorBaseStyle, 15)
				want := strings.Repeat("─", 15)
				if state == "not_configured" {
					want = strings.Repeat("━", 15)
				}
				if strip != want {
					t.Fatalf("neutral strip %q want %q", strip, want)
				}
			}
		})
	}
}
