package app

import (
	"context"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func stackFixture() operatorModel {
	m := dashboardTestModel()
	m.services.Complete = true
	m.acceptPageSelection(m.ticket())
	return m
}
func TestStackResponsiveSelectionAndEnter(t *testing.T) {
	for _, width := range []int{80, 120, 160} {
		t.Run(fmt.Sprint(width), func(t *testing.T) {
			m := stackFixture()
			m.width = width
			m.height = 24
			for i := 0; i < 35; i++ {
				m.services.Rows = append(m.services.Rows, operatorJourneyService(fmt.Sprintf("service-%02d", i)))
			}
			updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnd})
			m = updated.(operatorModel)
			for _, height := range []int{20, 24, 30} {
				m.height = height
				view := ansi.Strip(m.View())
				for _, want := range []string{"Stack › Services", "▌ 1 Stack", "› Services", "service-34", "Inspector · service-34", "NAME", "STATE", "? help"} {
					if !strings.Contains(view, want) {
						t.Fatalf("missing %q at %dx%d\n%s", want, width, height, view)
					}
				}
				rows := strings.Split(view, "\n")
				if len(rows) > height {
					t.Fatal("height overflow")
				}
				for _, row := range rows {
					if ansi.StringWidth(row) > width {
						t.Fatalf("width overflow: %q", row)
					}
				}
			}
			updated, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			opened := updated.(operatorModel)
			if opened.service != "service-34" || opened.journey != "detail" {
				t.Fatal("Enter opened different service")
			}
		})
	}
}
func TestStackObservationStatesAndUnknown(t *testing.T) {
	m := stackFixture()
	m.services.Rows[0].Running = "yes"
	m.services.Rows[1].Running = "unknown"
	m.services.Rows[0].HealthStatus = "unknown"
	m.services.Rows[1].HealthStatus = "unknown"
	view := ansi.Strip(m.View())
	for _, want := range []string{"2 services", "1 running", "● running", "Stack › Services"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q: %s", want, view)
		}
	}
	for _, noise := range []string{"Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown", "NEEDS ATTENTION"} {
		if strings.Contains(view, noise) {
			t.Fatalf("noise %q remained: %s", noise, view)
		}
	}
	m.services.Stale = true
	m.errorText = "Source unavailable"
	view = ansi.Strip(m.View())
	for _, want := range []string{"× offline", "Connecting to Core", "Source unavailable", "F5 retry"} {
		if !strings.Contains(view, want) {
			t.Fatalf("offline state missing %q: %s", want, view)
		}
	}
	m.errorText = ""
	m.services.Stale = false
	m.services.Rows = nil
	view = ansi.Strip(m.View())
	if !strings.Contains(view, "0 services") || !strings.Contains(view, "No services observed.") {
		t.Fatal(view)
	}
	m.services.Truncated = true
	view = ansi.Strip(m.View())
	if !strings.Contains(view, "more services exist") {
		t.Fatalf("truncated observation hidden: %s", view)
	}
	m.services.Truncated = false
	m.services.Rows = append(m.services.Rows, operatorJourneyService("private-prior-row"))
	m.epoch++
	view = ansi.Strip(m.View())
	if strings.Contains(view, "private-prior-row") || !strings.Contains(view, "Connecting to Core") {
		t.Fatal(view)
	}
	m.loading = true
	if !strings.Contains(ansi.Strip(m.View()), "Connecting to Core") {
		t.Fatal("missing pending load state")
	}
}
func TestStackFocusAndSafeSummary(t *testing.T) {
	m := stackFixture()
	m.services.Rows[0].DisplayName = "name\x1b[31m"
	view := m.View()
	if strings.Contains(view, "name\x1b") || !strings.Contains(view, `name\x1b[31m`) {
		t.Fatal("summary not escaped")
	}
	updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyTab})
	m = updated.(operatorModel)
	if view = m.View(); m.focus != 1 || m.stackPane != 1 || !strings.Contains(view, "? help") {
		t.Fatal(view)
	}
	m.custodyWarning = "retained-original"
	if !strings.Contains(m.View(), "retained-original") {
		t.Fatal("safety warning hidden")
	}
}

func TestStackAttentionAndSafetyFallback(t *testing.T) {
	m := stackFixture()
	m.services.Rows[0].Running = "no"
	m.services.Rows[0].HealthStatus = "unhealthy"
	m.services.Rows[1].Running = "yes"
	view := ansi.Strip(m.View())
	for _, want := range []string{"2 services", "1 running", "1 failing", "✕ failing", "● running", "▲ 1 needs attention", "demo-api unhealthy"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q\n%s", want, view)
		}
	}
	if strings.Count(view, "╭") != 1 || strings.Count(view, "╰") != 1 {
		t.Fatalf("stack frame was not a single outer frame\n%s", view)
	}
	operation, _, _ := terminalRefreshFixture(t)
	m.operation = &api.OperatorReadback{Operation: operation, Result: &api.OperatorResult{Summary: "Verified terminal result"}}
	m.terminalRefreshWarning = "source unavailable"
	view = m.View()
	for _, want := range []string{"Original service refresh failed:", "source unavailable", "Verified terminal result"} {
		if !strings.Contains(view, want) {
			t.Fatalf("safety fallback missing %q\n%s", want, view)
		}
	}
}

func TestStackFailedBootstrapRefreshSingleFlight(t *testing.T) {
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		reads++
		if r.Method != "GET" {
			t.Error("bootstrap mutated")
		}
		w.WriteHeader(http.StatusServiceUnavailable)
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "fixture-token")
	if err != nil {
		t.Fatal(err)
	}
	m := stackFixture()
	m.client = client
	m.ctx = context.Background()
	m.discovery = nil
	m.errorText = "Unavailable"
	if view := ansi.Strip(m.View()); !strings.Contains(view, "SL  Service Lasso") || !strings.Contains(view, "× offline") || !strings.Contains(view, "Connecting to Core") || !strings.Contains(view, "Unavailable") {
		t.Fatal(view)
	}
	updated, command := m.Update(tea.KeyMsg{Type: tea.KeyF5})
	m = updated.(operatorModel)
	if command == nil || !m.bootInFlight {
		t.Fatal("no bootstrap retry")
	}
	updated, duplicate := m.Update(tea.KeyMsg{Type: tea.KeyF5})
	m = updated.(operatorModel)
	if duplicate != nil {
		t.Fatal("duplicate bootstrap")
	}
	updated, _ = m.Update(command())
	m = updated.(operatorModel)
	if reads != 1 || m.bootInFlight || m.discovery != nil || !strings.Contains(ansi.Strip(m.View()), "× offline") {
		t.Fatal("bootstrap failure lost safe state")
	}
	_, retry := m.Update(tea.KeyMsg{Type: tea.KeyF5})
	if retry == nil {
		t.Fatal("failure could not retry")
	}
}
