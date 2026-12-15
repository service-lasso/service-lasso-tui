package app

import (
	"context"
	"encoding/json"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestOnboardingGateRecoveryAndNoGuessedLink(t *testing.T) {
	m := WithBrowserOnboarding(operatorModel{}, context.Background(), "http://localhost:1", "").(browserOnboardingModel)
	n, cmd := m.Update(onboardingRead{Status: api.OnboardingStatus{SetupRequired: true}})
	m = n.(browserOnboardingModel)
	if cmd == nil || m.started || !strings.Contains(m.View(), "not reported by Core") {
		t.Fatal("missing blank gate")
	}
	n, _ = m.Update(onboardingRead{Err: fmt.Errorf("sentinel-private")})
	m = n.(browserOnboardingModel)
	if m.started || strings.Contains(m.View(), "sentinel-private") || !strings.Contains(m.View(), "unverified") {
		t.Fatal("failed read cleared gate or leaked")
	}
	n, _ = m.Update(onboardingRead{Status: api.OnboardingStatus{FirstRunPending: true}})
	m = n.(browserOnboardingModel)
	if m.started {
		t.Fatal("ack gate skipped")
	}
	m.child = NewOperatorConnect(context.Background(), nil, "", api.AuthModeLocalAdmin)
	n, _ = m.Update(onboardingRead{})
	if !n.(browserOnboardingModel).started {
		t.Fatal("did not resume")
	}
}
func TestOnboardingValidatedOrigin(t *testing.T) {
	for _, v := range []string{"http://localhost:17700", "https://admin.example.test/", "http://[::1]:17700"} {
		if ValidateServiceAdminOrigin(v) != nil {
			t.Fatal(v)
		}
	}
	for _, v := range []string{"http://remote.test", "https://user:token@example.test", "https://admin.test/?token=x", "https://admin.test/setup", "javascript:alert(1)", "https://admin.test/#token"} {
		if ValidateServiceAdminOrigin(v) == nil {
			t.Fatal("unsafe origin admitted")
		}
	}
}
func TestSettingsScopedPersistenceAndHelpSearch(t *testing.T) {
	oldTheme, oldASCII := ActiveOperatorTheme(), operatorASCII
	t.Cleanup(func() { _ = SetOperatorTheme(oldTheme); SetOperatorASCII(oldASCII) })
	path := filepath.Join(t.TempDir(), "tui-preferences.json")
	os.WriteFile(path, []byte(`{"keysRevision":2,"foreign":{"keep":true}}`), 0600)
	m := operatorModel{journey: "overview", keysNoticePath: path, preferences: operatorPreferences{Theme: "dark", Cadence: "normal"}, width: 80, height: 24}
	n, _ := m.Update(registryKey(","))
	m = n.(operatorModel)
	if !m.settingsOpen || m.keyScope() != L3("settings", false) {
		t.Fatal("settings scope")
	}
	n, _ = m.Update(registryKey("right"))
	m = n.(operatorModel)
	if m.preferences.Theme != "light" {
		t.Fatal("theme change")
	}
	raw, _ := os.ReadFile(path)
	var saved map[string]json.RawMessage
	json.Unmarshal(raw, &saved)
	if saved["foreign"] == nil || string(saved["keysRevision"]) != "2" || saved["theme"] == nil {
		t.Fatal("metadata overwritten")
	}
	n, _ = m.Update(registryKey("esc"))
	m = n.(operatorModel)
	if m.settingsOpen || m.journey != "overview" {
		t.Fatal("settings exit")
	}
	m.helpOpen = true
	n, _ = m.Update(registryKey("/"))
	m = n.(operatorModel)
	n, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q?:")})
	m = n.(operatorModel)
	if m.helpQuery != "q?:" || !m.helpOpen || m.palette != nil {
		t.Fatal("search was not literal")
	}
	m.helpQuery = "restore"
	if !strings.Contains(strings.Join(m.operatorHelpContent(), "\n"), "Restore a backup") {
		t.Fatal("routine search")
	}
	n, _ = m.Update(registryKey("esc"))
	if n.(operatorModel).helpQuery != "" || !n.(operatorModel).helpOpen {
		t.Fatal("search Escape")
	}
}
func TestOnboardingSettingsHelpGoldenFrames(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			t.Setenv("NO_COLOR", "1")
			m := operatorModel{width: size[0], height: size[1], journey: "overview", preferences: operatorPreferences{Theme: "auto", Cadence: "normal"}}
			var frames []string
			for _, state := range []string{"checking", "notice", "no-url", "unavailable", "settings", "save-error", "help", "help-search", "help-empty"} {
				var view string
				switch state {
				case "checking", "notice", "no-url", "unavailable":
					b := browserOnboardingModel{width: size[0], height: size[1], checking: state == "checking", pending: state != "checking", failed: state == "unavailable", origin: "https://admin.example.test/"}
					if state == "no-url" {
						b.origin = ""
					}
					view = b.View()
				case "settings", "save-error":
					m.settingsOpen = true
					if state == "save-error" {
						m.settingsError = "Preferences could not be saved; session only."
					}
					view = m.settingsView()
				default:
					m.settingsOpen = false
					m.helpOpen = true
					m.helpQuery = ""
					if state == "help-search" {
						m.helpQuery = "restore"
						m.helpSearching = true
					}
					if state == "help-empty" {
						m.helpQuery = "nothing-matches"
					}
					view = m.operatorHelpView()
				}
				if len(strings.Split(view, "\n")) != size[1] {
					t.Fatal("height")
				}
				for _, line := range strings.Split(view, "\n") {
					if ansi.StringWidth(line) > size[0] {
						t.Fatal("width")
					}
				}
				frames = append(frames, "=== "+state+" ===\n"+view)
			}
			teatest.RequireEqualOutput(t, []byte(strings.Join(frames, "\n")))
		})
	}
}
