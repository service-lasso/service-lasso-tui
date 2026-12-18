package app

import (
	"fmt"
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorShellActualViewFixtures(t *testing.T) {
	for _, theme := range OperatorThemeNames() {
		for _, color := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s/color=%t", theme, color), func(t *testing.T) {
				withForcedColor(t, color)
				t.Setenv("NO_COLOR", "")
				if err := SetOperatorTheme(theme); err != nil {
					t.Fatal(err)
				}
				for _, size := range [][2]int{{60, 18}, {80, 24}, {120, 32}, {160, 45}, {200, 20}} {
					for _, state := range []string{"loaded", "missing", "empty", "failed", "inspection"} {
						m := dashboardTestModel()
						m.journey = "fleet"
						m.service = ""
						m.width = size[0]
						m.height = size[1]
						m.fleet = fleetAppFixture(true, false)
						m.acceptPageSelection(m.ticket())
						switch state {
						case "missing":
							m.invalidate()
							m.pageSelections = nil
							m.loading = true
							m.fleet = nil
						case "empty":
							m.fleet = nil
						case "failed":
							m.errorText = "Runtime read unavailable"
							m.warning = "retained operation requires refresh"
						case "inspection":
							m.navigationInspection = "Current field schema is unavailable. Refresh to retry."
						}
						rendered := m.View()
						lines := strings.Split(rendered, "\n")
						if len(lines) != m.height {
							t.Fatalf("%s %v got %d rows", state, size, len(lines))
						}
						for _, line := range lines {
							if ansi.StringWidth(line) > m.width {
								t.Fatalf("cell overflow %s %v: %q", state, size, line)
							}
						}
						plain := ansi.Strip(rendered)
						lastLine := lines[len(lines)-1]
						footerOK := strings.Contains(ansi.Strip(lastLine), "? help") || (state == "inspection" && strings.Contains(ansi.Strip(lastLine), operatorGlobalFooter))
						if !strings.Contains(plain, "Fleet") || !footerOK {
							t.Fatalf("missing heading/bottom footer %s: %s", state, plain)
						}
						for _, want := range map[string][]string{"loaded": {"Start all", "Automatic startup: off"}, "missing": {"Loading Fleet", "No read loaded for this selection."}, "empty": {"No rows to display."}, "failed": {"Error: Runtime read unavailable", "Retained warning:"}, "inspection": {"Current field schema is unavailable"}}[state] {
							if !strings.Contains(plain, want) {
								t.Fatalf("%s missing %q: %s", state, want, plain)
							}
						}
						if color && !strings.Contains(rendered, "\x1b[") {
							t.Fatal("ANSI fixture did not exercise styling")
						}

					}
				}
			})
		}
	}
}

func TestOperatorShellFooterIdentityAndL3Surface(t *testing.T) {
	withForcedColor(t, true)
	t.Setenv("NO_COLOR", "")
	m := dashboardTestModel()
	m.journey = "config"
	m.width = 120
	m.height = 32
	m.navigationInspection = operatorGlobalFooter
	view := m.View()
	plain := ansi.Strip(view)
	if strings.Count(plain, operatorGlobalFooter) != 1 {
		t.Fatal("literal inspection text was duplicated into the footer")
	}
	lines := strings.Split(plain, "\n")
	footer := lines[len(lines)-1]
	if strings.TrimSpace(footer) == operatorGlobalFooter || !strings.Contains(footer, "Esc back") || !strings.Contains(footer, "? help") {
		t.Fatal("literal inspection text impersonated a footer")
	}
	if strings.Contains(lines[10], "48;2;34;50;73") {
		t.Fatal("L3 empty surface styled as a navigation band")
	}
}

func TestOperatorShellSelectedOverflowAndCustody(t *testing.T) {
	withForcedColor(t, true)
	t.Setenv("NO_COLOR", "")
	m := dashboardTestModel()
	m.journey = "variables"
	m.width = 80
	m.height = 18
	m.row = 37
	for i := 0; i < 50; i++ {
		m.variables.Rows = append(m.variables.Rows, api.OperatorVariable{Name: fmt.Sprintf("field-%02d", i), Scope: "service", Resolution: "resolved"})
	}
	m.acceptPageSelection(m.ticket())
	m.custodyWarning = "retain original storage"
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "field-37") || strings.Contains(view, "> field-37") || !strings.Contains(view, "Storage custody: retain original storage") {
		t.Fatalf("lost priority rows: %s", view)
	}
	if m.row != 37 || len(m.variables.Rows) != 50 {
		t.Fatal("render altered selection or observation")
	}
	for _, size := range [][2]int{{1, 1}, {4, 2}, {20, 3}, {60, 8}} {
		m.width = size[0]
		m.height = size[1]
		lines := strings.Split(m.View(), "\n")
		if len(lines) > m.height {
			t.Fatal("short viewport overflow")
		}
		for _, line := range lines {
			if ansi.StringWidth(line) > m.width {
				t.Fatal("narrow viewport overflow")
			}
		}
	}
}

func TestOperatorShellPreservesLiteralInspectionChromeText(t *testing.T) {
	m := dashboardTestModel()
	m.journey = "config"
	m.width = 120
	m.height = 32
	m.navigationInspection = "Service Lasso  operator/v2 · literal schema label"
	if !strings.Contains(ansi.Strip(m.View()), m.navigationInspection) {
		t.Fatal("inspection text replaced by application header")
	}
}
