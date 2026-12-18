package app

import (
	"fmt"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func serviceDetailsModel(width, height int) operatorModel {
	m := operatorModel{journey: "detail", service: "@nginx", focus: 1, width: width, height: height,
		detail: &api.OperatorDetail{
			Summary: api.OperatorService{
				ServiceID: "@nginx", DisplayName: "NGINX", Description: "Managed reverse proxy",
				Running: "yes", HealthStatus: "healthy", Installed: "yes", Configured: "unknown",
			},
		},
	}
	m.acceptPageSelection(m.ticket())
	return m
}

func TestServiceDetailsPrimaryLayout(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 32}} {
		m := serviceDetailsModel(size[0], size[1])
		m.detail.Summary.Description = strings.Repeat("Proxy routes and health ", 24) + "\x1b[31m untrusted"
		check := func() string {
			screen := ansi.Strip(m.View())
			lines := strings.Split(screen, "\n")
			if len(lines) != size[1] {
				t.Fatalf("got %d rows at %v", len(lines), size)
			}
			for _, line := range lines {
				if ansi.StringWidth(line) != size[0] {
					t.Fatalf("unexpected row width at %v: %q", size, line)
				}
			}
			return screen
		}
		visible := check()
		for range len(m.rowLines()) {
			next, _ := m.Update(registryKey("down"))
			m = next.(operatorModel)
			visible += "\n" + check()
		}
		for _, text := range []string{"@nginx · NGINX", "● Running", "healthy", "Configured", "▌    o Overview", "a Actions", "l Logs"} {
			if !strings.Contains(visible, text) {
				t.Fatalf("missing %q at %v", text, size)
			}
		}
		for _, retired := range []string{"L2 · Stack", "SERVICE  @nginx"} {
			if strings.Contains(visible, retired) {
				t.Fatalf("retired chrome %q at %v", retired, size)
			}
		}
		m.detailTab = 1
		for i := range 30 {
			m.detail.Dependencies = append(m.detail.Dependencies, api.OperatorEdge{
				FromServiceID: fmt.Sprintf("dep-%02d", i), ToServiceID: "@nginx", Kind: "service", State: "satisfied",
			})
		}
		m.row = 31
		if screen := check(); !strings.Contains(screen, "dep-29 [satisfied]") || !strings.Contains(screen, "of ") {
			t.Fatalf("last dependency should be reachable at %v", size)
		}
		m.detailTab, m.row = 2, 0
		port := 8080
		m.detail.Endpoints = []api.OperatorEndpoint{{Label: "proxy", Protocol: "http", Port: &port}}
		if !strings.Contains(check(), "proxy") || !strings.Contains(check(), "http · 8080") {
			t.Fatalf("reported endpoint missing at %v", size)
		}
	}
}

func TestServiceDetailsShortcutsPreserveAdmissionAndTarget(t *testing.T) {
	for shortcut, destination := range map[string]string{"a": "lifecycle", "l": "logs"} {
		m := serviceDetailsModel(80, 24)
		key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(shortcut)}
		changed, _ := m.Update(key)
		next := changed.(operatorModel)
		if next.journey != destination || next.service != "@nginx" {
			t.Fatalf("shortcut %s selected %s/%s", shortcut, next.journey, next.service)
		}
		m.markFormReadFailed()
		safe, cmd := m.Update(key)
		if safe.(operatorModel).journey != destination || safe.(operatorModel).service != "@nginx" || cmd != nil || m.useServiceDetailsView() {
			t.Fatal("failed detail may change read sections only within its admitted service")
		}
	}
	m := serviceDetailsModel(80, 24)
	m.service = "echo-service"
	if m.useServiceDetailsView() {
		t.Fatal("foreign retained service detail must not supply a usable screen")
	}
}
