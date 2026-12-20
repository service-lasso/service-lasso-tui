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

func TestStackRuntimeViewBindsSelectedStatusAndIncidents(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := stackFixture()
	m.services.Rows[0].Running, m.services.Rows[1].Running = "yes", "no"
	now := time.Now().UTC()
	stamp := now.Format("2006-01-02T15:04:05.000Z")
	core, run, restarts := int64(310_000_000), int64(512_000), int64(2)
	incidents := []api.OperatorStackIncident{{At: stamp, ServiceID: "demo-api", Kind: "health_failed"}}
	msg := operatorStackRuntimeLoaded{
		ticket: m.ticket(), ids: []string{"demo-api", "demo-web"}, receipt: now,
		frame: api.OperatorStackRuntimeFrame{
			ObservedAt: stamp, CoreUptimeMS: &core,
			ActiveOperations: &api.OperatorStackOperations{Scope: "workspace", Count: 1},
			Rows: []api.OperatorStackServiceRuntime{
				{ServiceID: "demo-api", UptimeMS: &run, RestartCount: &restarts},
				{ServiceID: "demo-web", RestartCount: new(int64)},
			},
			Incidents: &incidents,
		},
	}
	updated, _ := m.Update(msg)
	m = updated.(operatorModel)
	for _, size := range [][2]int{{60, 18}, {80, 24}, {100, 28}, {112, 33}, {120, 32}, {160, 45}, {200, 20}} {
		m.width, m.height = size[0], size[1]
		view := ansi.Strip(m.View())
		for _, text := range []string{"Stack › Services", "demo-api", "8m 32s", "Restarts", "▲ 1 needs attention", "health check failed", "? help"} {
			if !strings.Contains(view, text) {
				t.Fatalf("%v did not render %q\n%s", size, text, view)
			}
		}
		if !strings.Contains(view, "NAME") || !strings.Contains(view, "STATE") || !strings.Contains(view, "UPTIME") || !strings.Contains(view, "PORT") {
			t.Fatalf("%v lost table columns\n%s", size, view)
		}
		if size[1] >= 34 && !strings.Contains(view, "Recent events") {
			t.Fatalf("%v omitted tall Recent events\n%s", size, view)
		}
		if size[1] < 34 && strings.Contains(view, "Recent events") {
			t.Fatalf("%v rendered Recent events on a short canvas\n%s", size, view)
		}
		for _, noise := range []string{"15M CHECKS", "RUN UPTIME", "NEEDS ATTENTION", "CORE UPTIME", "Unavailable", "N/R", "unknown", "observed summary"} {
			if strings.Contains(view, noise) {
				t.Fatalf("%v retained noise %q\n%s", size, noise, view)
			}
		}
		rows := strings.Split(view, "\n")
		if len(rows) != m.height || strings.Contains(view, "\x1b") {
			t.Fatalf("incorrect height or ANSI escape at %v", size)
		}
		for _, row := range rows {
			if ansi.StringWidth(row) > m.width {
				t.Fatalf("row overflows %v: %q", size, row)
			}
		}
	}
	updated, _ = m.Update(tea.KeyMsg{Type: tea.KeyDown})
	m = updated.(operatorModel)
	if view := ansi.Strip(m.View()); !strings.Contains(view, "Inspector · demo-web") || !strings.Contains(view, "■ stopped") || !strings.Contains(view, "Restarts      0") {
		t.Fatalf("selected metrics did not follow service identity\n%s", view)
	}
	if view := ansi.Strip(m.View()); strings.Contains(view[strings.Index(view, "Inspector · demo-web"):], "8m 32s") {
		t.Fatalf("stopped inspector inherited another service's uptime\n%s", view)
	}
	m.request++
	msg.frame.CoreUptimeMS = new(int64)
	m.acceptStackRuntime(msg)
	if value := m.stackRuntime.frame.CoreUptimeMS; value == nil || *value != core {
		t.Fatal("late response replaced current runtime frame")
	}
	m.services.Rows[1].Generation = "new-generation"
	if _, status := m.stackServiceRuntimeFor(m.services.Rows[1], now); status != "Unavailable" {
		t.Fatalf("old generation's service telemetry was reused: %s", status)
	}
}

func TestStackRuntimeUnavailableAndEmptyAreDifferent(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 112, 33
	now := time.Now()
	for _, tc := range []struct {
		message operatorStackRuntimeLoaded
	}{
		{operatorStackRuntimeLoaded{err: &api.OperatorPublicError{Code: "permission_denied"}}},
		{operatorStackRuntimeLoaded{err: &api.OperatorPublicError{Code: "not_found"}}},
		{operatorStackRuntimeLoaded{err: &api.OperatorPublicError{Code: "source_unavailable"}}},
		{operatorStackRuntimeLoaded{receipt: now}},
		{operatorStackRuntimeLoaded{receipt: now, frame: api.OperatorStackRuntimeFrame{Incidents: &[]api.OperatorStackIncident{}}}},
		{operatorStackRuntimeLoaded{receipt: now.Add(-time.Minute)}},
	} {
		msg := tc.message
		msg.ticket = m.ticket()
		m.acceptStackRuntime(msg)
		view := ansi.Strip(m.View())
		if !strings.Contains(view, "Inspector · demo-api") || !strings.Contains(view, "■ stopped") {
			t.Fatalf("runtime failure hid the service observation\n%s", view)
		}
		for _, noise := range []string{"Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown", "0 active", "Core incidents", "No recent Core incidents", "Restarts", "Uptime"} {
			if strings.Contains(view, noise) {
				t.Fatalf("runtime failure invented or leaked %q\n%s", noise, view)
			}
		}
	}
}
func TestStackRuntimeReadsEmptyAdmittedOverview(t *testing.T) {
	m := stackFixture()
	m.services.Rows = nil
	m.width, m.height = 112, 33
	m.ctx = context.Background()
	m.binding = selectedOperatorTestContext("a")
	page := api.OperatorPage[api.OperatorService]{
		SnapshotID: "empty", SourceRevision: "empty-revision", ExpiresAt: "2099-10-08T00:00:00.000Z",
		Rows: []api.OperatorService{},
	}
	runtimeReads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.RequestURI() {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(map[string]any{
				"contractVersion": "service-lasso-durable-reconciliation-context.v1", "context": m.binding,
			})
		case "/api/operator/v2/stack-runtime":
			runtimeReads++
			stamp := time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
			json.NewEncoder(w).Encode(map[string]any{
				"contractVersion": api.OperatorContract, "requestId": "request", "generatedAt": stamp,
				"data": map[string]any{"observedAt": stamp, "coreUptimeMs": 42000, "activeOperations": map[string]any{"scope": "workspace", "count": 0}, "rows": []any{}, "incidents": []any{}},
			})
		default:
			t.Errorf("unexpected route %s", r.URL.RequestURI())
			w.WriteHeader(http.StatusBadRequest)
		}
	}))
	defer server.Close()
	var err error
	m.client, err = api.NewClient(server.URL, server.Client(), "fixture-token")
	if err != nil {
		t.Fatal(err)
	}
	updated, cmd := m.Update(operatorLoaded{Ticket: m.ticket(), Data: operatorOverviewRead{Page: page}})
	current := updated.(operatorModel)
	if runtimeReads != 0 || cmd == nil || !strings.Contains(current.View(), "No services observed.") {
		t.Fatal("overview publication waited for or skipped the empty runtime read")
	}
	updated, _ = current.Update(cmd())
	if view := ansi.Strip(updated.(operatorModel).View()); runtimeReads != 1 || !strings.Contains(view, "0 services") || !strings.Contains(view, "No services observed.") || strings.Contains(view, "42s") || strings.Contains(view, "0 active · workspace") {
		t.Fatalf("empty dashboard promoted runtime-only metrics\n%s", view)
	}
}

func TestStackRunUptimeTableOnlyForConfirmedRunning(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	for _, size := range [][2]int{{120, 32}, {80, 24}} {
		for _, running := range []string{"no", "unknown", "", "yes"} {
			for _, sampled := range []bool{false, true} {
				m := stackFixture()
				m.width, m.height = size[0], size[1]
				m.services.Rows = m.services.Rows[:1]
				m.services.Rows[0].Running = running
				now := time.Now().UTC()
				m.stackRuntime.pending = !sampled
				run := int64(512000)
				if sampled {
					m.acceptStackRuntime(operatorStackRuntimeLoaded{ticket: m.ticket(), ids: []string{"demo-api"}, receipt: now,
						frame: api.OperatorStackRuntimeFrame{ObservedAt: now.Format("2006-01-02T15:04:05.000Z"), Rows: []api.OperatorStackServiceRuntime{{ServiceID: "demo-api", UptimeMS: &run}}}})
				}
				view := ansi.Strip(m.View())
				rows := strings.Split(view, "\n")
				header := -1
				rowLine := ""
				for i, line := range rows {
					if strings.Contains(line, "UPTIME") && strings.Contains(line, "NAME") {
						header = i
					}
					if header >= 0 && i == header+1 {
						rowLine = line
					}
					if ansi.StringWidth(line) > size[0] {
						t.Fatalf("row overflow at %v: %q", size, line)
					}
				}
				if header < 0 || !strings.Contains(rowLine, "demo-api") {
					t.Fatalf("missing table at %v\n%s", size, view)
				}
				want := ""
				if running == "yes" && sampled {
					want = "8m 32s"
				}
				if got := strings.Contains(rowLine, "8m 32s"); got != (want != "") {
					t.Fatalf("%v running=%q sampled=%v: uptime cell %q, want %q\n%s", size, running, sampled, rowLine, want, view)
				}
				if strings.Contains(rowLine, "Pending") || strings.Contains(rowLine, "unknown") || strings.Contains(rowLine, "Unavailable") {
					t.Fatalf("row noise at %v: %q", size, rowLine)
				}
				if running == "yes" && sampled {
					if !strings.Contains(view, "Uptime        8m 32s") || !strings.Contains(view, "Started       8m ago") {
						t.Fatalf("inspector lost confirmed running facts at %v\n%s", size, view)
					}
				}
				if running == "no" && strings.Contains(view, "Uptime        ") {
					t.Fatalf("stopped inspector invented uptime at %v\n%s", size, view)
				}
				if len(rows) != size[1] {
					t.Fatalf("height changed at %v", size)
				}
			}
		}
	}
}
