package app

import (
	"context"
	"fmt"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorThemeHomeCellBoundsAndSelection(t *testing.T) {
	for _, width := range []int{80, 120, 160} {
		for _, height := range []int{20, 24, 30} {
			t.Run(fmt.Sprintf("%dx%d", width, height), func(t *testing.T) {
				m := dashboardTestModel()
				m.width = width
				m.height = height
				m.acceptPageSelection(m.ticket())
				m.services.Complete = true
				m.row = 1
				view := ansi.Strip(m.View())
				for _, want := range []string{"Stack › Services", "▌ 1 Stack", "› Services", "2 services", "NAME", "STATE", "UPTIME", "PORT", "demo-web", "Inspector · demo-web", "? help"} {
					if !strings.Contains(view, want) {
						t.Fatalf("missing %q\n%s", want, view)
					}
				}
				for _, noise := range []string{"HEALTH", "NEEDS ATTENTION", "OPERATION", "CORE UPTIME", "ID: demo-web", "Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown"} {
					if strings.Contains(view, noise) {
						t.Fatalf("noise %q remained\n%s", noise, view)
					}
				}
				rows := strings.Split(view, "\n")
				if len(rows) > height {
					t.Fatal("height overflow")
				}
				for _, row := range rows {
					if ansi.StringWidth(row) > width {
						t.Fatalf("width overflow %q", row)
					}
				}
			})
		}
	}
}

func TestOperatorThemeHomeDoesNotPromoteUnavailableTelemetry(t *testing.T) {
	m := dashboardTestModel()
	m.acceptPageSelection(m.ticket())
	m.services.Complete = true
	m.services.Rows[0].Running = "no"
	m.services.Rows[0].HealthStatus = "unknown"
	m.services.Rows[1].Running = "yes"
	m.services.Rows[1].HealthStatus = "unknown"
	view := ansi.Strip(m.operatorStackView())
	for _, want := range []string{"2 services", "1 running", "1 stopped", "■ stopped", "● running", "Stack › Services"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q\n%s", want, view)
		}
	}
	for _, noise := range []string{"0/2 checked", "Stopped / unknown", "unverified", "Unavailable", "unknown", "NEEDS ATTENTION"} {
		if strings.Contains(view, noise) {
			t.Fatalf("noise %q remained\n%s", noise, view)
		}
	}
	m.epoch++
	if view = ansi.Strip(m.operatorStackView()); strings.Contains(view, "demo-api") || !strings.Contains(view, "Connecting to Core") {
		t.Fatal("rendered prior selection")
	}
}

func TestOperatorThemeUsesActualViewsAndPreservesSafety(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := dashboardTestModel()
	m.journey, m.service = "lifecycle", "demo-api"
	m.custodyWarning = "custody retained"
	m.errorText = "permission denied"
	view := m.View()
	for _, want := range []string{"▌    a Actions", "demo-api", "custody retained", "permission denied"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q\n%s", want, view)
		}
	}
	if strings.Contains(view, "L2 · Stack") || strings.Contains(view, "[a Actions]") {
		t.Fatalf("retired chrome rendered\n%s", view)
	}
	if strings.Contains(view, "\x1b") {
		t.Fatal("monochrome contains ANSI")
	}
	for _, name := range operatorViews {
		if operatorViewLabel(name) == "" {
			t.Fatalf("missing %s tab", name)
		}
	}
}

func TestOperatorThemeCompactTabsKeepActiveView(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	for _, section := range operatorServiceSections {
		m := dashboardTestModel()
		m.width, m.journey, m.service = 80, section.Journey, "demo-api"
		m.navigationSectionMode(section)
		view := m.View()
		found := false
		for _, item := range m.serviceRailItems() {
			if item.Active && strings.Contains(view, "▌    "+item.Key+" "+item.Label) {
				found = true
			}
		}
		if !found {
			t.Fatalf("active section hidden for %s\n%s", section.Journey, view)
		}
	}
	for i, root := range operatorRoots {
		m := dashboardTestModel()
		m.width, m.journey, m.service = 80, root, ""
		view := ansi.Strip(m.View())
		if root == "overview" {
			if !strings.Contains(view, "▌ 1 Stack") || !strings.Contains(view, "› Services") {
				t.Fatalf("active rail destination hidden for %s\n%s", root, view)
			}
			continue
		}
		if !strings.Contains(view, fmt.Sprintf("▌ %d %s", i+1, operatorRootLabels[i])) {
			t.Fatalf("active root hidden for %s\n%s", root, view)
		}
	}
}

func TestOperatorThemedDetailKeepsKeyboardSections(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.journey, m.service = "detail", "demo-api"
	m.acceptPageSelection(m.ticket())
	m.discovery.Capabilities = []api.OperatorCapability{{ID: "read_detail", Availability: api.OperatorAvailability{Supported: true, Available: true}}}
	// Dependencies remain available as a local read panel; L2 numeric keys
	// cannot switch the parent view or detail content.
	for _, key := range []string{"1", "2", "3", "4", "5", "6"} {
		updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)})
		got := updated.(operatorModel)
		if cmd != nil || got.journey != "detail" || got.service != "demo-api" || got.detailTab != 0 {
			t.Fatalf("L2 digit %s escaped item", key)
		}
	}
	updated, read := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'d'}})
	m = updated.(operatorModel)
	if read == nil || m.detailTab != 1 || m.journey != "detail" || m.service != "demo-api" {
		t.Fatal("dependency section lost selected service read")
	}
	loaded, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: api.OperatorDetail{Summary: operatorJourneyService("demo-api"), Dependencies: []api.OperatorEdge{{FromServiceID: "dependency", ToServiceID: "demo-api", Kind: "service", State: "satisfied"}}}})
	m = loaded.(operatorModel)
	if !strings.Contains(m.View(), "dependency [satisfied]") {
		t.Fatal("dependency section omitted observed edge")
	}
	// Retained endpoint observations still require current read admission.
	m.detailTab = 2
	port := 8080
	m.detail.Endpoints = []api.OperatorEndpoint{{Label: "public-web", Protocol: "http", Port: &port, Availability: api.OperatorAvailability{Available: true}}}
	if !strings.Contains(m.View(), "public-web") || !strings.Contains(m.View(), "http · 8080") {
		t.Fatal("endpoint read panel lost")
	}
	m.epoch++
	if strings.Contains(m.View(), "public-web") {
		t.Fatal("retained detail escaped current-selection guard")
	}
}

func TestOperatorCompactInspectorAndConnectionProfile(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := dashboardTestModel()
	m.width = 80
	m.height = 20
	m.acceptPageSelection(m.ticket())
	m.connection = "local\nprofile"
	view := ansi.Strip(m.View())
	for _, want := range []string{"Stack › Services", "2 services", "demo-api", "Inspector · demo-api", "Enter open", "? help"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q\n%s", want, view)
		}
	}
	for _, noise := range []string{"Unavailable", "live 5s", "ID: demo-api", "Runtime:", "1–6 views", "\x1b"} {
		if strings.Contains(view, noise) {
			t.Fatalf("noise %q remained\n%s", noise, view)
		}
	}
	lines := strings.Split(view, "\n")
	serviceLine, inspectorLine := -1, -1
	for i, line := range lines {
		if strings.Contains(line, "demo-api") && !strings.Contains(line, "Inspector") && serviceLine < 0 {
			serviceLine = i
		}
		if strings.Contains(line, "Inspector · demo-api") {
			inspectorLine = i
		}
	}
	if serviceLine < 0 || inspectorLine <= serviceLine {
		t.Fatal("compact inspector did not stack below services")
	}
}

func TestOperatorOverviewReadAgeOnlyAfterAdmittedSuccess(t *testing.T) {
	m := dashboardTestModel()
	page := api.OperatorPage[api.OperatorService]{SnapshotID: "observed", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorService{operatorJourneyService("demo-api")}}
	ticket := m.ticket()
	before := time.Now()
	updated, _ := m.Update(operatorLoaded{Ticket: ticket, Data: operatorOverviewRead{Page: page}})
	m = updated.(operatorModel)
	if m.overviewObservedAt.Before(before) || !strings.Contains(m.overviewReadAge(time.Now()), "updated ") {
		t.Fatal("successful validated read did not record receipt")
	}
	observed := m.overviewObservedAt
	updated, _ = m.Update(operatorLoaded{Ticket: m.ticket(), Err: &api.OperatorPublicError{Code: "source_unavailable"}})
	m = updated.(operatorModel)
	if m.overviewObservedAt != observed {
		t.Fatal("failed read renewed receipt age")
	}
	m.epoch++
	updated, _ = m.Update(operatorLoaded{Ticket: ticket, Data: operatorOverviewRead{Page: page}})
	m = updated.(operatorModel)
	if m.overviewObservedAt != observed || m.overviewReadAge(time.Now()) != "read age unavailable" {
		t.Fatal("obsolete read acquired freshness")
	}
}

func TestOperatorCompactMonitorRetainsFourServiceRows(t *testing.T) {
	m := dashboardTestModel()
	m.width = 80
	m.height = 24
	m.acceptPageSelection(m.ticket())
	for i := 0; i < 10; i++ {
		m.services.Rows = append(m.services.Rows, operatorJourneyService(fmt.Sprintf("service-%02d", i)))
	}
	m.row = 7
	view := ansi.Strip(m.View())
	if strings.Count(view, "service-") < 4 {
		t.Fatalf("compact list lost useful service rows\n%s", view)
	}
	if !strings.Contains(view, "Inspector · service-05") || !strings.Contains(view, "service-05") {
		t.Fatal("compact selected service/inspector lost")
	}
	for _, line := range strings.Split(view, "\n") {
		if strings.Contains(line, "▌") && strings.Contains(line, "…") {
			t.Fatalf("compact tile truncated %q", line)
		}
	}
}

func TestOperatorThemeOnlyAdvertisesAdmittedCancellation(t *testing.T) {
	m := stackFixture()
	m.journey = "detail"
	m.width, m.height = 120, 30
	operation, _, _ := terminalRefreshFixture(t)
	operation.ActionID = "update_download"
	operation.Status, operation.Phase, operation.Outcome = "running", "downloading_update", nil
	m.operation = &api.OperatorReadback{Operation: operation}
	if strings.Contains(m.View(), "C cancel") {
		t.Fatal("cancellation hint shown for unsupported operation")
	}
	m.operation.Operation.CancellationSupported = true
	if !strings.Contains(m.View(), "C cancel") {
		t.Fatal("cancellation hint missing for an eligible operation")
	}
	m.cancelAttempted = true
	if strings.Contains(m.View(), "C cancel") {
		t.Fatal("cancellation hint invites repeating a cancellation request")
	}

	m.cancelAttempted = false
	m.logSearchDraft = &operatorDraft{}
	if strings.Contains(m.View(), "C cancel") {
		t.Fatal("cancellation hint shown while the search editor owns the keyboard")
	}
	m.logSearchDraft = nil
	outcome := "succeeded"
	m.operation.Operation.Outcome = &outcome
	m.operation.Operation.Status, m.operation.Operation.Phase = "succeeded", "completed"
	if !strings.Contains(m.View(), "x clear settled") {
		t.Fatal("clear hint missing for a settled operation")
	}
	m.draft.Dirty = true
	if strings.Contains(m.View(), "x clear settled") {
		t.Fatal("clear hint shown while a draft owns the keyboard")
	}
}

func TestOperatorResponsiveStackMatrix(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	for _, size := range [][2]int{{60, 18}, {80, 24}, {100, 28}, {112, 33}, {120, 32}, {160, 45}, {200, 20}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			m := stackFixture()
			m.width, m.height = size[0], size[1]
			for i := 0; i < 35; i++ {
				m.services.Rows = append(m.services.Rows, operatorJourneyService(fmt.Sprintf("service-%02d", i)))
			}
			updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnd})
			m = updated.(operatorModel)
			view := ansi.Strip(m.View())
			for _, want := range []string{"Stack › Services", "▌ 1 Stack", "› Services", "service-34", "Inspector · service-34", "? help"} {
				if !strings.Contains(view, want) {
					t.Fatalf("missing %q\n%s", want, view)
				}
			}
			for _, noise := range []string{"Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown", "Incident history", "[1 Stack]", "> service-34"} {
				if strings.Contains(view, noise) {
					t.Fatalf("noise %q remained\n%s", noise, view)
				}
			}
			if strings.Contains(view, "\x1b") {
				t.Fatal("monochrome escaped")
			}
			rows := strings.Split(view, "\n")
			if len(rows) > m.height {
				t.Fatal("height overflow")
			}
			for _, row := range rows {
				if ansi.StringWidth(row) > m.width {
					t.Fatalf("width overflow %q", row)
				}
			}
			updated, _ = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			opened := updated.(operatorModel)
			if opened.service != "service-34" || opened.journey != "detail" {
				t.Fatal("Enter selected a different observation")
			}
			m.errorText = "Source unavailable"
			m.services.Stale = true
			view = ansi.Strip(m.View())
			for _, want := range []string{"× offline", "Stack › Services", "Connecting to Core", "Source unavailable", "F5 retry", "q quit", "? help"} {
				if !strings.Contains(view, want) {
					t.Fatalf("lost failure/recovery %q\n%s", want, view)
				}
			}
		})
	}
}

func TestOperatorTallStackKeepsAttentionNearObservation(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 160, 45
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "NAME") || !strings.Contains(view, "STATE") {
		t.Fatal("missing service column headings")
	}
	if strings.Contains(view, "needs attention") {
		t.Fatalf("attention line shown with no attention items\n%s", view)
	}
	rows := strings.Split(view, "\n")
	if len(rows) != m.height || !strings.Contains(rows[m.height-2], "╰") {
		t.Fatalf("frame did not extend into the empty attention row\n%s", view)
	}
	m.services.Rows[0].HealthStatus = "unhealthy"
	view = ansi.Strip(m.View())
	rows = strings.Split(view, "\n")
	attention := -1
	for i, row := range rows {
		if strings.Contains(row, "▲ 1 needs attention") {
			attention = i
			break
		}
	}
	if attention != len(rows)-2 {
		t.Fatalf("attention line not directly above footer at row %d/%d\\n%s", attention, len(rows), view)
	}
}

func TestOperatorResponsiveSemanticStatusAndBottomRecovery(t *testing.T) {
	for _, test := range []struct {
		running, health string
		want            lipgloss.Color
	}{{"no", "healthy", operatorCoral}, {"yes", "unhealthy", operatorAmber}, {"yes", "healthy", operatorGreen}, {"yes", "unknown", operatorMuted}} {
		if got := stackStatusColor(api.OperatorService{Running: test.running, HealthStatus: test.health}); got != test.want {
			t.Fatalf("wrong status color %s/%s", test.running, test.health)
		}
	}
	m := stackFixture()
	m.width, m.height = 160, 45
	rows := strings.Split(ansi.Strip(m.View()), "\n")
	footer := rows[m.height-1]
	if len(rows) != m.height || !strings.Contains(footer, "Enter open") || !strings.Contains(footer, "S start") || !strings.Contains(footer, "R restart") || !strings.Contains(footer, "? help") || strings.Contains(footer, "X stop") {
		t.Fatalf("contextual footer not at terminal bottom: %q", footer)
	}
}

func TestStackSectionsUseSelectedService(t *testing.T) {
	for _, test := range []struct{ key, journey string }{{"o", "detail"}, {"i", "history"}, {"l", "logs"}} {
		m := stackFixture()
		m.ctx = context.Background()
		m.row = 1
		updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
		m = updated.(operatorModel)
		loaded, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: api.OperatorDetail{Summary: operatorJourneyService("demo-web")}})
		m = loaded.(operatorModel)
		updated, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(test.key)})
		got := updated.(operatorModel)
		if got.journey != test.journey || got.service != "demo-web" {
			t.Fatalf("section %s opened %s/%s", test.key, got.journey, got.service)
		}
	}
	m := stackFixture()
	m.row = 1
	m.epoch++
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if got := updated.(operatorModel); cmd != nil || got.journey != "overview" || got.service != m.service {
		t.Fatal("item opened without admitted service")
	}
}

func TestStackWideHeaderShowsObservationAndMonitorStates(t *testing.T) {
	m := monitorFixture(t)
	m.width, m.height = 112, 33
	m.connection = "default@127.0.0.1:19881"
	m.overviewObservedAt = time.Now()
	if view := ansi.Strip(m.View()); !strings.Contains(view, "● live · 127.0.0.1:19881") {
		t.Fatalf("live header lost endpoint\n%s", view)
	}
	m.overviewPaused = true
	if view := ansi.Strip(m.View()); !strings.Contains(view, "● live · 127.0.0.1:19881") || !strings.Contains(m.operatorHelpView(), "Space Resume") {
		t.Fatalf("paused Stack lost live header or Resume help\n%s", view)
	}
	m.overviewPaused = false
	m.services.Stale = true
	if view := ansi.Strip(m.View()); !strings.Contains(view, "● live · 127.0.0.1:19881") || strings.Contains(view, "Unavailable") || strings.Contains(view, "unknown") {
		t.Fatalf("stale retained view leaked noise\n%s", view)
	}
	m.errorText = "Source unavailable"
	view := ansi.Strip(m.View())
	for _, want := range []string{"× offline · 127.0.0.1:19881", "Connecting to Core", "Source unavailable", "F5 retry", "? help"} {
		if !strings.Contains(view, want) {
			t.Fatalf("offline header/state missing %q\n%s", want, view)
		}
	}
}
