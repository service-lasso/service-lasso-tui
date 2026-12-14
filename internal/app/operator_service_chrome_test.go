package app

import (
	"fmt"
	"github.com/charmbracelet/x/ansi"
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
				if section.Key == "B" {
					m.detailTab = 1
				}
				if section.Key == "t" {
					m.detailTab = 3
				}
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
				for _, want := range []string{"SERVICE  @nginx · NGINX", "● RUNNING · healthy", "Managed reverse proxy", "more:"} {
					if !strings.Contains(screen, want) {
						t.Fatalf("missing %q: %s", want, screen)
					}
				}
				for _, s := range operatorServiceSections {
					if !strings.Contains(screen, s.Key+" "+s.Label) {
						t.Fatalf("missing key %s: %s", s.Key, screen)
					}
				}
				if strings.Index(screen, "└") > strings.Index(screen, "L2 ·") || strings.Index(screen, "L2 ·") > strings.Index(screen, "o Overview") && section.Key != "o" {
					t.Fatalf("chrome order: %s", screen)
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
