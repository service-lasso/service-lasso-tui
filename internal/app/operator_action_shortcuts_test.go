package app

import (
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestAction269ServiceShortcutsDescendAdjacentAndRestore(t *testing.T) {
	for _, actionKey := range []string{"S", "X", "R", "L", "D"} {
		for _, source := range []string{"overview", "logs", "config", "detail"} {
			t.Run(actionKey+source, func(t *testing.T) {
				m := stackFixture()
				m.ctx = context.Background()
				m.journey = source
				if source == "overview" {
					m.service = ""
				} else {
					m.service = "demo-api"
				}
				m.row, m.scroll = 1, 0
				m.acceptPageSelection(m.ticket())
				old := m
				next, _ := shortcutKey(m, actionKey)
				m = next
				expectedLevel := 3
				if source == "overview" {
					expectedLevel = 2
				}
				if m.navigationLevel() != expectedLevel || m.serviceShortcutAction != serviceActionForKey(actionKey) || m.draft.Dirty {
					t.Fatal("shortcut changed scope or drafted before availability")
				}
				if source == "overview" {
					m.loading = false
					m.acceptPageSelection(m.ticket())
					m.lifecycle = pointerLifecycle269()
					m.selectServiceShortcut()
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
					if m.navigationLevel() != 3 {
						t.Fatal("Enter skipped guarded task")
					}
				}
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
				if m.navigationLevel() != 2 || m.draft.Dirty {
					t.Fatal("Esc did not leave guarded task")
				}
				if source != "overview" && (m.journey != old.journey || m.row != old.row || m.scroll != old.scroll) {
					t.Fatal("Esc lost originating section or selection")
				}
				if source == "overview" {
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
					if m.navigationLevel() != 1 || m.row != old.row {
						t.Fatal("second Esc lost Stack row")
					}
				}
			})
		}
	}
}
func pointerLifecycle269() *api.OperatorLifecycleAvailability {
	value := operatorReloadLifecycleFixture()
	return &value
}

func TestAction269SectionsAreScopedAndBackupsDistinct(t *testing.T) {
	for _, section := range operatorServiceSections {
		m := stackFixture()
		m.ctx = context.Background()
		m.journey = "detail"
		m.service = "demo-api"
		m.acceptPageSelection(m.ticket())
		m, _ = shortcutKey(m, section.Key)
		if m.navigationLevel() != 2 || m.journey != section.Journey || !m.navigationSectionCurrent(section) {
			t.Fatalf("wrong section %s: %s tab%d", section.Key, m.journey, m.configTab)
		}
	}
	m := stackFixture()
	m.service = ""
	m.ctx = context.Background()
	m.acceptPageSelection(m.ticket())
	before := m.request
	m, _ = shortcutKey(m, "r")
	if m.request != before {
		t.Fatal("legacy r refreshed L1")
	}
}
func TestAction269FleetRestartRequiresReadbackAndStopsOnEscape(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.fleet = fleetAppFixture(true, false)
	m.acceptPageSelection(m.ticket())
	m, _ = shortcutKey(m, "W")
	if m.fleetRestart == nil || m.navigationLevel() != 2 || m.fleetShortcutAction != api.OperatorStopAll || !strings.Contains(m.navigationItem, "Restart all") {
		t.Fatal("W did not select adjacent Stop-all stage")
	}
	op, _, _ := terminalRefreshFixture(t)
	op.ActionID = api.OperatorStopAll
	op.Scope = api.OperatorRuntimeScope
	op.ServiceID = ""
	op.Status = "succeeded"
	m.operation = &api.OperatorReadback{Operation: op}
	sequence := *m.fleetRestart
	sequence.StopID = op.OperationID
	m.fleetRestart = &sequence
	m.loading = false
	if m.fleetRestartReady() || m.advanceFleetRestart() != nil {
		t.Fatal("submission substituted for durable readback")
	}
	sequence.Readback = true
	m.fleetRestart = &sequence
	if !m.fleetRestartReady() {
		t.Fatal("successful readback not eligible for independent next preview")
	}
	m.navigationTaskOpen = true
	earlier := m
	next, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if command != nil || m.fleetRestart != nil || m.operation == nil || m.operation.Operation.OperationID != op.OperationID || m.advanceFleetRestart() != nil {
		t.Fatal("Esc lost Stop result or left executable restart intent")
	}
	if earlier.fleetRestart == nil || earlier.fleetRestart.AwaitingStart {
		t.Fatal("later reducer mutated earlier restart model")
	}
}
func TestAction269KeysNoticePersistsOnlyPresentation(t *testing.T) {
	directory := t.TempDir()
	path := filepath.Join(directory, "tui-preferences.json")
	if err := os.WriteFile(path, []byte(`{"theme":"light"}`), 0600); err != nil {
		t.Fatal(err)
	}
	m := operatorModel{keysNotice: true, keysNoticePath: path}
	m.acknowledgeKeysNotice()
	bytes, err := os.ReadFile(path)
	if err != nil || !strings.Contains(string(bytes), `"keysRevision": 2`) || !strings.Contains(string(bytes), `"theme": "light"`) || m.keysNotice {
		t.Fatal("notice did not preserve metadata")
	}
	info, _ := os.Stat(path)
	if info.Mode().Perm()&0077 != 0 {
		t.Fatal("presentation metadata is not private")
	}
}
func TestAction269DeclaresExactScopeAndLiteralTaskKeys(t *testing.T) {
	for _, source := range []string{"overview", "logs", "config", "inbox", "security"} {
		m := stackFixture()
		m.journey = source
		m.acceptPageSelection(m.ticket())
		if source == "overview" || source == "inbox" || source == "security" {
			m.service = ""
			m.acceptPageSelection(m.ticket())
		}
		for _, key := range []string{"S", "X", "R", "L", "D"} {
			_, ok := m.bindings().Match(m.keyScope(), registryKey(key))
			want := source == "overview" || source == "logs" || source == "config"
			if ok != want {
				t.Fatalf("%s bound in %s =%v", key, source, ok)
			}
		}
	}
	m := configChrome249(t)
	m.ctx = context.Background()
	m.beginEdit()
	for _, text := range []string{"S", "X", "R", "L", "D", "q", "?", ":"} {
		before := m.draft.Text
		m, _ = shortcutKey(m, text)
		if m.draft.Text != before+text {
			t.Fatal("shortcut escaped focused editor")
		}
	}

}
