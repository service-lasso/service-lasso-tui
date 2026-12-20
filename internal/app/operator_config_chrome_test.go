package app

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func configChrome249(t *testing.T) operatorModel {
	t.Helper()
	_, discovery, _ := terminalRefreshFixture(t)
	ready := api.OperatorAvailability{Supported: true, Available: true}
	fields := []api.OperatorField{{Selector: "enabled", Type: "boolean", Value: json.RawMessage(`false`), Constraints: json.RawMessage(`{}`), Availability: ready}, {Selector: "autostart", Type: "boolean", Value: json.RawMessage(`false`), Constraints: json.RawMessage(`{}`), Availability: ready}}
	form := configHistoryFormFixture()
	form.Fields = fields
	form.Catalogs = []api.OperatorCatalog{{Selector: "files", Type: "file_entry", Availability: ready, Slots: []api.OperatorCatalogSlot{{}}}}
	m := operatorModel{ctx: context.Background(), discovery: &discovery, journey: "config", focus: 1, epoch: 1, request: 1, service: "demo-api", binding: selectedOperatorTestContext("a"), width: 160, height: 48, config: &form}
	m.acceptPageSelection(m.ticket())
	return m
}

func TestConfig249EditorChromeTracksActualLocalSelection(t *testing.T) {
	m := configChrome249(t)
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if !strings.Contains(m.navigationBreadcrumb(), "Field editor: enabled") {
		t.Fatalf("editor not named: %s", m.navigationBreadcrumb())
	}
	view := m.View()
	if strings.Count(view, "Enter review all changes") != 1 || strings.Contains(view, "Enter continue") || strings.Contains(m.navigationFooter(), "quote") {
		t.Fatalf("conflicting Config Enter hint: %s", view)
	}
	m.width = 60
	if !strings.Contains(m.View(), "Esc back") {
		t.Fatal("minimum-width Config editor hides Escape recovery")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("f"), Alt: true})
	if !strings.Contains(m.navigationBreadcrumb(), "Field editor: autostart") {
		t.Fatalf("next field not named: %s", m.navigationBreadcrumb())
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("k"), Alt: true})
	if !strings.Contains(m.navigationBreadcrumb(), "Collection editor: files") {
		t.Fatalf("collection not named: %s", m.navigationBreadcrumb())
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.journey != "config" || m.row != 0 {
		t.Fatal("Escape lost Config selection")
	}
}

func TestConfig249EnterStillStagesAndRequestsReview(t *testing.T) {
	m := configChrome249(t)
	m.config.Catalogs = []api.OperatorCatalog{}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if cmd == nil || !m.loading || len(m.draft.ConfigOperations) != 1 || m.draft.ConfigOperations[0].Selector != "enabled" {
		t.Fatalf("advertised Enter failed: cmd=%v loading=%v ops=%v error=%s draft=%+v", cmd != nil, m.loading, m.draft.ConfigOperations, m.errorText, m.draft)
	}
	m.loading = false
	m.draft.Preview = &api.OperatorPreview{}
	if !strings.Contains(m.navigationBreadcrumb(), "Review configuration changes") || strings.Contains(m.navigationFooter(), "review all changes") {
		t.Fatal("preview retained field-edit chrome")
	}
}
