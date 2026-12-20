package app

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestConfigFilterRetainedFormAfterDeniedObservation(t *testing.T) {
	m := configWorkspaceFixture(t)
	m.beginListFilter()
	m.listFilter.Query = "enabled"
	m.listFilter.Focused = false
	m.setObservation(m.observationScope(), observationPoll{Failures: 1, RetentionAllowed: false})
	m.errorText = "Access denied"
	if len(m.rowLines()) != 0 {
		t.Fatal("denied rows admitted")
	}
	if got := m.listFilterIndices(); len(got) != 0 {
		t.Fatalf("denied retained Config candidates: %v", got)
	}
	if m.useListFilterView() || m.listFilterEligible() {
		t.Fatal("denied filter opened or rendered")
	}
	visible := ansi.Strip(m.View())
	if strings.Contains(visible, "enabled =") || !strings.Contains(visible, "Access denied") {
		t.Fatal("denied retained values leaked or reason hidden")
	}
}

func TestConfigWorkspaceAndEditorResultRejectBlockedObservation(t *testing.T) {
	m := configWorkspaceFixture(t)
	ticket := m.ticket()
	m.configExternal = &ticket
	m.navigationTaskOpen = true
	m.setObservation(m.observationScope(), observationPoll{Failures: 1, RetentionAllowed: false})
	if m.canStartConfigWorkspace() || m.beginConfigExternal() != nil {
		t.Fatal("blocked form opened editor")
	}
	command := m.acceptConfigExternal(configExternalResult{Owner: &ticket, Form: *m.config, Operations: []api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}}})
	if command != nil || m.draft.Preview != nil || m.draft.Dirty || len(m.stagedConfigOperations()) != 0 {
		t.Fatal("blocked editor result staged or previewed")
	}
}

func TestFocusedListFilterSuppressesParentTabsAndKeepsReceipt(t *testing.T) {
	for _, root := range []bool{false, true} {
		m := configWorkspaceFixture(t)
		m.width = 80
		m.height = 24
		if root {
			m = dashboardTestModel()
			m.width = 80
			m.height = 24
			m.focus = 1
			m.service = ""
			m.acceptPageSelection(m.ticket())
		}
		held := &terminalRefreshHeldStore{raw: []byte("held-record")}
		m.saved = []byte("held-record")
		m.store = fileOperationStore{path: "source-only", held: held}
		m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "mcp-operation-00000000-0000-0000-0000-000000000000", ActionID: "service_start", Status: "running", Phase: "executing"}}
		m.beginListFilter()
		visible := ansi.Strip(m.View())
		if strings.Contains(visible, "[1 Stack]") || strings.Contains(visible, "[c Config]") || strings.Contains(visible, "o Overview   a Actions") || strings.Contains(visible, "1 Stack  2 Fleet") {
			t.Fatal("focused filter retained parent tabs")
		}
		if !strings.Contains(visible, m.operation.Operation.OperationID) || !strings.Contains(visible, "service_start running/executing") {
			t.Fatalf("filter hid operation receipt: %s", visible)
		}
		if string(m.saved) != "held-record" || held.removed {
			t.Fatal("filter altered operation custody")
		}
	}
}

func TestConfigFilterFailedFormDoesNotReintroduceRetainedSelectors(t *testing.T) {
	m := configWorkspaceFixture(t)
	m.beginListFilter()
	m.listFilter.Query = "enabled"
	m.listFilter.Focused = false
	m.markFormReadFailed()
	m.errorText = "Current form denied"
	if len(m.listFilterIndices()) != 0 || m.useListFilterView() || m.listFilterEligible() {
		t.Fatal("failed form reintroduced old candidates")
	}
	_ = m.View()
	ticket := m.ticket()
	m.configExternal = &ticket
	m.navigationTaskOpen = true
	if m.canStartConfigWorkspace() {
		t.Fatal("failed form admitted config workspace")
	}
	if cmd := m.acceptConfigExternal(configExternalResult{Owner: &ticket, Form: *m.config, Operations: []api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}}}); cmd != nil || len(m.stagedConfigOperations()) != 0 || m.errorText != "Current form denied" {
		t.Fatal("failed editor result reached preview or replaced diagnostic")
	}
}
