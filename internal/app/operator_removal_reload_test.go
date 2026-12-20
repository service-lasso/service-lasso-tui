package app

import (
	"context"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func operatorRemovalFormFixture(reason *string) api.OperatorRemovalForm {
	disposition := "unknown"
	if reason == nil {
		disposition = "eligible_remove"
	}
	expected := "service-removal-revision"
	availability := api.OperatorAvailability{Supported: true, Available: reason == nil, ReasonCode: reason}
	form := api.OperatorRemovalForm{
		ServiceID: "demo-api", DefinitionRevision: "definition", Generation: "generation",
		Categories: []api.OperatorRemovalCategory{
			{Code: "runtime_artifacts", Disposition: disposition},
			{Code: "config", Disposition: "retain"},
			{Code: "userdata", Disposition: "retain"},
			{Code: "backups", Disposition: "retain"},
			{Code: "logs", Disposition: "retain"},
			{Code: "private_recovery", Disposition: "retain"},
		},
		Availability:     availability,
		ExpectedRevision: &expected,
	}
	if reason != nil {
		form.ExpectedRevision = nil
	}
	return form
}

func operatorReloadLifecycleFixture() api.OperatorLifecycleAvailability {
	ready := api.OperatorAvailability{Supported: true, Available: true}
	definition, generation, epoch, revision := "definition", "generation", "epoch", "revision"
	form := api.OperatorLifecycleAvailability{
		ServiceID: "demo-api", DefinitionRevision: &definition, Generation: &generation, ModelEpoch: &epoch,
		Availability: ready, Capabilities: []api.OperatorCapability{}, MutationBindings: []api.OperatorMutationBinding{},
	}
	for _, id := range []string{"service_install", "service_configure", "service_start", "service_stop", "service_restart", "update_check", "update_download", "service_reload"} {
		form.Capabilities = append(form.Capabilities, api.OperatorCapability{
			ID: id, Availability: ready, RequiredProfile: "operator",
			RequiredScopes:     []string{"service-lasso:read", "service-lasso:lifecycle:write"},
			ConfirmationPolicy: "required", BindingRequirements: []string{"definition_revision", "runtime_generation", "model_epoch"},
		})
		form.MutationBindings = append(form.MutationBindings, api.OperatorMutationBinding{ActionID: id, Availability: ready, ExpectedRevision: &revision})
	}
	return form
}

func TestHelpShowsServiceRemovalAndReloadBindings(t *testing.T) {
	m := dashboardTestModel()
	m.journey = "overview"
	m.helpOpen = true
	if strings.Contains(m.View(), "Reload service") || strings.Contains(m.View(), "Remove service") {
		t.Fatal("L1 help advertises service task shortcuts")
	}
	m.journey, m.service = "detail", "demo-api"
	if !strings.Contains(m.View(), "Reload service") || !strings.Contains(m.View(), "Remove service") || !strings.Contains(m.View(), "exact Core typed phrase required") || !strings.Contains(m.View(), "sections") || !strings.Contains(m.navigationTabs(), "a Actions") || !strings.Contains(m.navigationTabs(), "d Dependencies") {
		t.Fatal("service actions/removal sections are unreachable")
	}
}

func TestRemovalUnavailableShowsCoreReasonAndDoesNotDraft(t *testing.T) {
	for _, reason := range []string{"platform_unsupported", "service_running", "service_has_dependents", "service_protected"} {
		t.Run(reason, func(t *testing.T) {
			code := reason
			m := dashboardTestModel()
			m.journey, m.service = "removal", "demo-api"
			form := operatorRemovalFormFixture(&code)
			m.removal = &form
			m.acceptPageSelection(m.ticket())
			if !m.pageSelectionCurrent() {
				t.Fatal("removal fixture selection was not admitted")
			}
			if m.beginEdit() != nil || m.draft.Dirty || m.draft.Action != "" {
				t.Fatal("unavailable removal created an executable draft")
			}
			view := m.View()
			if !strings.Contains(view, "Removal unavailable") || !strings.Contains(view, operatorReason(m.removal.Availability)) {
				t.Fatalf("removal reason %s was not shown in the view", reason)
			}
		})
	}
}

func TestReloadShortcutSelectsLifecycleReloadRow(t *testing.T) {
	m := dashboardTestModel()
	m.journey, m.service, m.focus = "lifecycle", "demo-api", 1
	m.pendingLifecycleAction = "service_reload"
	lifecycle := operatorReloadLifecycleFixture()
	ticket := m.ticket()
	updated, _ := m.Update(operatorLoaded{Ticket: ticket, Data: lifecycle})
	result := updated.(operatorModel)
	if result.pendingLifecycleAction != "" {
		t.Fatal("reload selection intent was not consumed")
	}
	want := -1
	for index, capability := range lifecycle.Capabilities {
		if capability.ID == "service_reload" {
			want = index
		}
	}
	if want < 0 || result.row != want {
		t.Fatalf("reload row not selected: got %d want %d", result.row, want)
	}
}

func TestRemovalSuccessReturnsToServices(t *testing.T) {
	ready := api.OperatorAvailability{Supported: true, Available: true}
	m := dashboardTestModel()
	m.journey, m.service = "removal", "demo-api"
	m.ctx = context.Background()
	m.binding = selectedOperatorTestContext("a")
	m.discovery = &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{
		ID: "read_overview", Availability: ready, RequiredProfile: "observer",
		RequiredScopes: []string{"service-lasso:read"}, ConfirmationPolicy: "none", BindingRequirements: []string{},
	}}}
	running := api.OperatorOperation{
		OperationID: "removal-operation", ServiceID: "demo-api", ActionID: "service_remove_retain_data",
		Targets: []string{"demo-api"}, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: "2026-10-08T00:00:00.000Z", UpdatedAt: "2026-10-08T00:00:01.000Z", ExpiresAt: "2099-10-08T00:00:00.000Z",
	}
	outcome := "succeeded"
	done := running
	done.Status, done.Phase, done.Outcome, done.UpdatedAt = "succeeded", "completed", &outcome, "2026-10-08T00:00:02.000Z"
	m.operation = &api.OperatorReadback{Operation: running}
	m.pollRequest, m.pollInFlight = 1, true
	updated, command := m.Update(operatorPoll{Epoch: m.epoch, Sequence: 1, ID: running.OperationID, Binding: m.binding,
		Readback: api.OperatorReadback{Operation: done}})
	result := updated.(operatorModel)
	if result.service != "" || result.journey != "overview" {
		t.Fatalf("removal success did not return to Services: service=%q journey=%q", result.service, result.journey)
	}
	if command == nil {
		t.Fatal("removal success did not request a fresh Services read")
	}
	if result.operation == nil || result.operation.Operation.Status != "succeeded" {
		t.Fatal("authoritative removal readback was lost")
	}
}

func TestRemovalFailureAndUnknownRemainDistinct(t *testing.T) {
	for _, state := range []struct{ status, phase string }{{"failed", "failed"}, {"unknown_after_crash", "unknown_after_crash"}} {
		t.Run(state.status, func(t *testing.T) {
			outcome := state.status
			operation := api.OperatorOperation{
				OperationID: "removal-operation", ServiceID: "demo-api", ActionID: "service_remove_retain_data",
				Targets: []string{"demo-api"}, Status: state.status, Phase: state.phase, Outcome: &outcome,
				CorrelationID: "correlation", CreatedAt: "2026-10-08T00:00:00.000Z",
				UpdatedAt: "2026-10-08T00:00:01.000Z", ExpiresAt: "2099-10-08T00:00:00.000Z",
			}
			m := dashboardTestModel()
			m.journey, m.service = "removal", "demo-api"
			m.operation = &api.OperatorReadback{Operation: operation}
			view := m.View()
			if !strings.Contains(view, "service_remove_retain_data "+state.status+"/"+state.phase) {
				t.Fatalf("%s removal state was not rendered distinctly", state.status)
			}
		})
	}
}

func TestRemovalPreviewEscapeDeclinesWithoutExecute(t *testing.T) {
	m := dashboardTestModel()
	m.journey, m.service = "removal", "demo-api"
	escalation := "confirm service-remove-retain-data " + strings.Repeat("a", 32)
	confirmation := "confirmation"
	expires := "2099-10-08T00:00:00.000Z"
	preview := api.OperatorPreview{
		PlanID: "plan", ServiceID: "demo-api", ActionID: "service_remove_retain_data",
		DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch",
		Targets: []string{"demo-api"}, Effects: []string{"detach_registration", "remove_eligible_artifact", "retain_data", "retain_recovery"},
		Availability: api.OperatorAvailability{Supported: true, Available: true},
		Confirmation: api.OperatorConfirmation{Required: true, ID: &confirmation, PhraseKey: &escalation, ExpiresAt: &expires},
		ExpiresAt:    expires,
	}
	m.draft = operatorDraft{Action: "service_remove_retain_data", Service: "demo-api", Expected: "revision",
		Definition: "definition", Context: m.binding, Preview: &preview, Dirty: true, Input: []byte(`{"retainData":true}`)}
	updated, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	result := updated.(operatorModel)
	if command != nil {
		t.Fatal("declining removal dispatched a command")
	}
	if result.draft.Action != "" || result.draft.Preview != nil || result.draft.Dirty || result.draft.Sent {
		t.Fatal("declined removal draft was retained as executable")
	}
	if result.operation != nil {
		t.Fatal("declined removal created an operation")
	}
}
