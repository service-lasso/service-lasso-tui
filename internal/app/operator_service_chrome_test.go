package app

import (
	"fmt"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func TestEveryServiceSectionSharesChrome(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		for _, section := range operatorServiceSections {
			t.Run(fmt.Sprintf("%dx%d/%s", size[0], size[1], section.Key), func(t *testing.T) {
				m := serviceDetailsModel(size[0], size[1])
				m.journey = section.Journey
				m.navigationSectionMode(section)
				m.acceptPageSelection(m.ticket())
				screen := ansi.Strip(m.View())
				lines := strings.Split(screen, "\n")
				if len(lines) != size[1] {
					t.Fatalf("height %d: %s", len(lines), screen)
				}
				for _, line := range lines {
					if ansi.StringWidth(line) > size[0] {
						t.Fatalf("overflow: %q", line)
					}
				}
				for _, want := range []string{"@nginx · NGINX", "● Running"} {
					if !strings.Contains(screen, want) {
						t.Fatalf("missing %q: %s", want, screen)
					}
				}
				for _, retired := range []string{"SERVICE  ", "L2 ·", "more:", "[p Access]"} {
					if strings.Contains(screen, retired) {
						t.Fatalf("retired chrome %q still rendered: %s", retired, screen)
					}
				}
				for _, item := range m.serviceRailItems() {
					if !strings.Contains(screen, item.Key+" "+item.Label) {
						t.Fatalf("missing rail section %s %s: %s", item.Key, item.Label, screen)
					}
					if item.Active && !strings.Contains(screen, "▌"+item.Key+" "+item.Label) {
						t.Fatalf("active rail section not marked: %s", screen)
					}
				}
				if !strings.Contains(screen, "? help") || strings.Contains(screen, "Ctrl+C") {
					t.Fatalf("footer contract missing: %s", screen)
				}
			})
		}
	}
}

func TestServiceHeaderUnknownAndSelectedIdentity(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.service = "@other"
	header := strings.Join(m.serviceHeader(76), "\n")
	for _, want := range []string{"SERVICE  @other", "unknown", "? UNKNOWN"} {
		if !strings.Contains(header, want) {
			t.Fatalf("missing %s: %s", want, header)
		}
	}
	if strings.Contains(header, "NGINX") || strings.Contains(header, "uptime") {
		t.Fatal("borrowed another service observation")
	}
	m = serviceDetailsModel(80, 24)
	m.detail.Summary.Running = "no"
	if !strings.Contains(strings.Join(m.serviceHeader(76), "\n"), "■ STOPPED") {
		t.Fatal("stopped state missing")
	}
	m.detail.Summary.Running = "yes"
	m.detail.Summary.HealthStatus = "unhealthy"
	if !strings.Contains(strings.Join(m.serviceHeader(76), "\n"), "▲ DEGRADED") {
		t.Fatal("reported unhealthy state missing")
	}
}

func TestServiceHeaderRejectsForeignSameIDObservation(t *testing.T) {
	for _, kind := range []string{"epoch", "binding", "failed"} {
		m := serviceDetailsModel(80, 24)
		switch kind {
		case "epoch":
			m.epoch++
		case "binding":
			m.binding = selectedOperatorTestContext("other")
		case "failed":
			m.failedFormSelections = map[string]operatorPageSelection{"detail": m.pageSelections["detail"]}
		}
		header := strings.Join(m.serviceHeader(76), "\n")
		if strings.Contains(header, "NGINX") || strings.Contains(header, "RUNNING") {
			t.Fatalf("%s leaked foreign detail: %s", kind, header)
		}
	}
	m := serviceDetailsModel(80, 24)
	m.navigationTaskOpen = true
	if m.useServiceDetailsView() {
		t.Fatal("L3 entered service detail renderer")
	}
	m.journey = "logs"
	if m.useLogsView() {
		t.Fatal("L3 entered service log renderer")
	}
}

func TestServiceHeaderRejectsForeignOverviewPage(t *testing.T) {
	for _, kind := range []string{"epoch", "binding", "stale", "expired"} {
		m := serviceDetailsModel(80, 24)
		row := m.detail.Summary
		m.detail = nil
		m.services = operatorPageState[api.OperatorService]{Snapshot: "observed", Expiry: "2099-01-01T00:00:00Z", Rows: []api.OperatorService{row}}
		m.pageSelections["overview"] = operatorPageSelection{Epoch: m.epoch, Binding: m.binding}
		switch kind {
		case "epoch":
			m.epoch++
		case "binding":
			m.binding = selectedOperatorTestContext("other")
		case "stale":
			m.services.Stale = true
		case "expired":
			m.services.Expiry = "2000-01-01T00:00:00Z"
		}
		header := strings.Join(m.serviceHeader(76), "\n")
		if strings.Contains(header, "NGINX") || strings.Contains(header, "RUNNING") {
			t.Fatalf("%s leaked foreign overview: %s", kind, header)
		}
	}
}

func TestServiceHeaderPreservesLabelsAndStoppedObservation(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.detail.Summary.DisplayName = "my_service"
	m.detail.Summary.Description = "my_description"
	m.detail.Summary.Running = "no"
	m.detail.Summary.HealthStatus = "unhealthy"
	header := strings.Join(m.serviceHeader(76), "\n")
	for _, want := range []string{"my_service", "my_description", "■ STOPPED · unhealthy"} {
		if !strings.Contains(header, want) {
			t.Fatalf("missing %q: %s", want, header)
		}
	}
	if strings.Contains(header, "DEGRADED") {
		t.Fatal("health overrode stopped process observation")
	}
}
