package app

import (
	"fmt"
	"os"
	"strings"
	"testing"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/muesli/termenv"
)

func withForcedColor(t *testing.T, enabled bool) {
	t.Helper()
	previous := tuiColorForced
	previousProfile := lipgloss.ColorProfile()
	tuiColorForced = &enabled
	if enabled {
		lipgloss.SetColorProfile(termenv.TrueColor)
	}
	t.Cleanup(func() {
		tuiColorForced = previous
		lipgloss.SetColorProfile(previousProfile)
		_ = SetOperatorTheme(OperatorThemeDefault)
	})
}

// Issue #188: theme names parse exactly and invalid values return a clear error.
func TestOperatorThemeParsingAndValidation(t *testing.T) {
	for _, name := range OperatorThemeNames() {
		if err := ValidateOperatorTheme(name); err != nil {
			t.Fatalf("valid theme %q rejected: %v", name, err)
		}
		if err := SetOperatorTheme(name); err != nil || ActiveOperatorTheme() != name {
			t.Fatalf("theme %q not applied: %v", name, err)
		}
	}
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })
	for _, invalid := range []string{"purple", "high contrast", "LIGHT"} {
		err := ValidateOperatorTheme(invalid)
		if err == nil || !strings.Contains(err.Error(), "default, light or high-contrast") {
			t.Fatalf("invalid theme %q did not return a clear error: %v", invalid, err)
		}
	}
	if err := SetOperatorTheme(OperatorThemeHighContrast); err != nil {
		t.Fatal(err)
	}
	if err := SetOperatorTheme("purple"); err == nil || ActiveOperatorTheme() != OperatorThemeHighContrast {
		t.Fatal("invalid theme changed the active theme")
	}
}

// Issue #188: NO_COLOR beats every theme and produces no escapes.
func TestOperatorThemeNoColorOverridesEveryTheme(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	withForcedColor(t, true)
	for _, name := range OperatorThemeNames() {
		if err := SetOperatorTheme(name); err != nil {
			t.Fatal(err)
		}
		m := stackFixture()
		m.width, m.height = 120, 32
		if view := m.View(); strings.Contains(view, "\x1b") {
			t.Fatalf("theme %q escaped under NO_COLOR", name)
		}
	}
}

// Issue #188: every theme renders the same words and markers at the reference
// sizes while using different styling. The committed goldens are ANSI-stripped
// text, so any layout or semantic drift across themes fails here.
func TestOperatorThemesShareTextAndDifferInStyle(t *testing.T) {
	t.Setenv("NO_COLOR", "")
	withForcedColor(t, true)
	for _, size := range []struct {
		width, height int
		golden        string
	}{
		{120, 32, "testdata/theme-120x32.golden"},
		{80, 24, "testdata/theme-80x24.golden"},
	} {
		t.Run(fmt.Sprintf("%dx%d", size.width, size.height), func(t *testing.T) {
			rendered := map[string]string{}
			for _, name := range OperatorThemeNames() {
				if err := SetOperatorTheme(name); err != nil {
					t.Fatal(err)
				}
				m := stackFixture()
				m.width, m.height = size.width, size.height
				raw := m.View()
				if !strings.Contains(raw, "\x1b[") {
					t.Fatalf("theme %q produced no styling", name)
				}
				stripped := ansi.Strip(raw)
				if os.Getenv("UPDATE_GOLDEN") == "1" {
					if err := os.MkdirAll("testdata", 0700); err != nil {
						t.Fatal(err)
					}
					if err := os.WriteFile(size.golden, []byte(stripped), 0600); err != nil {
						t.Fatal(err)
					}
				}
				golden, err := os.ReadFile(size.golden)
				if err != nil {
					t.Fatalf("read golden (run with UPDATE_GOLDEN=1 to create): %v", err)
				}
				if stripped != string(golden) {
					t.Fatalf("theme %q text differs from golden\n--- got ---\n%s\n--- want ---\n%s", name, stripped, golden)
				}
				rendered[name] = raw
			}
			for i := 1; i < len(OperatorThemeNames()); i++ {
				name := OperatorThemeNames()[i]
				if rendered[name] == rendered[OperatorThemeDefault] {
					t.Fatalf("theme %q is not styled differently from default", name)
				}
			}
		})
	}
}
