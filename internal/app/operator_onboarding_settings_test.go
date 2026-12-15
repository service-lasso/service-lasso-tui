package app

import (
	"context"
	"encoding/json"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
	"net/http"
	"net/http/httptest"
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
	_ = SetOperatorTheme("dark")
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
	beforeSearch := m.View()
	m.helpQuery = "restore"
	if !strings.Contains(strings.Join(m.operatorHelpContent(), "\n"), "Restore a backup") {
		t.Fatal("routine search")
	}
	if m.View() == beforeSearch || !strings.Contains(m.View(), "Restore a backup") {
		t.Fatal("search did not change View to matching routine")
	}
	m.helpQuery = "nothing-matches"
	if !strings.Contains(m.View(), "No matching Help") {
		t.Fatal("no-match View missing")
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

func TestOnboardingPartialPositiveAndUnsupportedFallback(t *testing.T) {
	for _, status := range []api.OnboardingStatus{{SetupRequired: true}, {FirstRunPending: true}} {
		m := browserOnboardingModel{child: operatorModel{}, width: 80, height: 24}
		n, _ := m.Update(onboardingRead{Status: status, Err: fmt.Errorf("unavailable")})
		m = n.(browserOnboardingModel)
		if m.started || !m.pending {
			t.Fatal("partial positive skipped")
		}
		n, _ = m.Update(onboardingRead{Err: fmt.Errorf("unavailable")})
		if n.(browserOnboardingModel).started {
			t.Fatal("unknown cleared observed gate")
		}
	}
	m := browserOnboardingModel{child: NewOperatorConnect(context.Background(), nil, "", api.AuthModeLocalAdmin)}
	n, _ := m.Update(onboardingRead{Err: fmt.Errorf("unsupported")})
	if !n.(browserOnboardingModel).started {
		t.Fatal("ordinary unsupported startup blocked")
	}
}

func TestConnectChosenTargetGatesBeforeCredential(t *testing.T) {
	calls := 0
	s := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls++
		if r.URL.Path == "/api/setup/status" {
			w.Write([]byte(`{"setup":{"contractVersion":"service-lasso.setup-status.v1","setupMode":true,"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false}}}}`))
		} else {
			w.Write([]byte(`{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false}}}`))
		}
	}))
	defer s.Close()
	receiver := lifetime.NewReceiver()
	ctx := lifetime.WithReceiver(context.Background(), receiver)
	m := WithBrowserOnboarding(NewOperatorConnect(ctx, receiver, s.URL, api.AuthModeLocalAdmin), ctx, "", "").(connectionModel)
	if m.Init() != nil || calls != 0 {
		t.Fatal("unconfirmed URL probed")
	}
	m, cmd := connectKey(m, registryKey("enter"))
	if cmd != nil || calls != 0 {
		t.Fatal("target not confirmed")
	}
	m, cmd = connectKey(m, registryKey("enter"))
	if cmd == nil || calls != 0 || m.child == nil {
		t.Fatal("chosen target missing policy gate")
	}
	n, _ := m.Update(cmd())
	m = n.(connectionModel)
	if !strings.Contains(m.View(), "Finish first-run") || calls != 2 || m.credential != "" {
		t.Fatal("first-run did not precede credential")
	}
}

func TestSettingsGlobalHelpRestoresSettings(t *testing.T) {
	m := operatorModel{settingsOpen: true, journey: "overview", width: 80, height: 24}
	n, _ := m.Update(registryKey("?"))
	m = n.(operatorModel)
	if m.keyScope().Task != "help" || !strings.Contains(m.View(), "Keyboard help") {
		t.Fatal("global Help hidden by settings")
	}
	n, _ = m.Update(registryKey("esc"))
	m = n.(operatorModel)
	if !m.settingsOpen || m.helpOpen || !strings.Contains(m.View(), "Presentation preferences") {
		t.Fatal("Help did not restore settings")
	}
}

func TestHelpCompactSearchRetainsWholeGuardedTopic(t *testing.T) {
	for _, width := range []int{80, 120} {
		m := operatorModel{width: width, height: 24, journey: "overview", helpOpen: true, helpQuery: "restore"}
		view := m.View()
		normalized := strings.Join(strings.Fields(ansi.Strip(view)), " ")
		if !strings.Contains(normalized, "Restore a backup") || !strings.Contains(normalized, "confirm.") {
			t.Fatal("compact search truncated guarded final step")
		}
		if !operatorModelSettingsOverlay(m) {
			t.Fatal("test helper")
		}
	}
}
func operatorModelSettingsOverlay(m operatorModel) bool {
	m.helpOpen = false
	m.settingsOpen = true
	return m.observationOverlay()
}

func TestOnboardingDelayedNormalRetainsOnlyStartupNavigation(t *testing.T) {
	makeModel := func() browserOnboardingModel {
		return browserOnboardingModel{child: operatorModel{journey: "overview", bootInFlight: true, focus: 1, epoch: 1, connection: "default"}, width: 80, height: 24, checking: true}
	}
	m := makeModel()
	first := m.View()
	if !strings.Contains(first, "Checking public") {
		t.Fatal("first frame not immediate")
	}
	for _, key := range []string{"down", "down", "enter"} {
		n, cmd := m.Update(registryKey(key))
		m = n.(browserOnboardingModel)
		if cmd != nil {
			t.Fatal("probe-time navigation executed command")
		}
	}
	pending := m.child.(operatorModel).pendingNavigation
	if pending == nil || !pending.open || len(pending.keys) != 2 {
		t.Fatal("startup intent lost")
	}
	n, _ := m.Update(onboardingRead{})
	m = n.(browserOnboardingModel)
	if !m.started || m.child.(operatorModel).pendingNavigation == nil {
		t.Fatal("clear gate lost startup owner's intent")
	}
	m = makeModel()
	for _, key := range []string{"down", "down", "enter"} {
		n, _ := m.Update(registryKey(key))
		m = n.(browserOnboardingModel)
	}
	n, _ = m.Update(onboardingRead{Status: api.OnboardingStatus{SetupRequired: true}})
	m = n.(browserOnboardingModel)
	if m.child.(operatorModel).pendingNavigation != nil {
		t.Fatal("notice retained navigation")
	}
	m = makeModel()
	for _, key := range []string{"down", "S"} {
		n, _ := m.Update(registryKey(key))
		m = n.(browserOnboardingModel)
	}
	if m.child.(operatorModel).pendingNavigation != nil {
		t.Fatal("mutation gesture retained navigation")
	}
}

func TestSettingsOpensFromEffectiveStartupChoice(t *testing.T) {
	oldTheme, oldASCII := operatorPresentationThemeChoice, operatorASCII
	t.Cleanup(func() { _ = SetOperatorTheme(oldTheme); SetOperatorASCII(oldASCII) })
	m := operatorModel{journey: "overview", preferences: operatorPreferences{Theme: "dark", Cadence: "normal"}}
	if err := ConfigurePresentation("light", true, true); err != nil {
		t.Fatal(err)
	}
	n, _ := m.Update(registryKey(","))
	m = n.(operatorModel)
	if m.preferences.Theme != "light" || !m.preferences.ASCII {
		t.Fatal("settings ignored explicit startup selection after model construction")
	}
	n, _ = m.Update(registryKey("right"))
	if n.(operatorModel).preferences.Theme != "high-contrast" {
		t.Fatal("cycling did not start at active choice")
	}
}

func TestSettingsUnrelatedChangePreservesSavedStartupDefaults(t *testing.T) {
	oldTheme, oldASCII := operatorPresentationThemeChoice, operatorASCII
	t.Cleanup(func() { _ = SetOperatorTheme(oldTheme); SetOperatorASCII(oldASCII) })
	file := filepath.Join(t.TempDir(), "tui-preferences.json")
	os.WriteFile(file, []byte(`{"theme":"dark","ascii":false,"keysRevision":2,"foreign":{"keep":true}}`), 0600)
	m := operatorModel{journey: "overview", keysNoticePath: file, preferences: operatorPreferences{Theme: "dark", Cadence: "normal"}}
	_ = ConfigurePresentation("light", true, true)
	m.beginSettings()
	for _, row := range []int{2, 3} {
		m.settingsRow = row
		m.settingsKey("right")
	}
	raw, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	var saved map[string]json.RawMessage
	if json.Unmarshal(raw, &saved) != nil {
		t.Fatal("invalid preferences")
	}
	if string(saved["theme"]) != `"dark"` || string(saved["ascii"]) != "false" || string(saved["keysRevision"]) != "2" || saved["foreign"] == nil || string(saved["cadence"]) != `"slow"` || string(saved["mouse"]) != "true" {
		t.Fatal("unrelated settings persisted temporary startup overrides")
	}
}
