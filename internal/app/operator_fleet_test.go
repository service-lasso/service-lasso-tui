package app

import (
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestFleetDraftHasRuntimeScopeAndEscNeverSubmits(t *testing.T) {
	m := dashboardTestModel()
	m.binding = selectedOperatorTestContext("a")
	m.journey, m.focus, m.row = "fleet", 1, 0
	m.acceptPageSelection(m.ticket())
	revision := "runtime-fresh"
	ready := api.OperatorAvailability{Supported: true, Available: true}
	m.fleet = &api.OperatorFleetAvailability{
		RuntimeRevision: revision, Generation: "generation", ModelEpoch: "epoch", Availability: ready,
		MutationBindings: []api.OperatorMutationBinding{{ActionID: api.OperatorStartAll, ExpectedRevision: &revision, Availability: ready}},
	}
	if cmd := m.beginEdit(); cmd != nil || !m.draft.Dirty || m.draft.Scope != api.OperatorRuntimeScope ||
		m.draft.Service != "" || m.draft.Action != api.OperatorStartAll || !m.draftSelectionCurrent() {
		t.Fatal("selected runtime action failed to stage an isolated draft")
	}
	if cmd := m.editKey(tea.KeyMsg{Type: tea.KeyEsc}); cmd != nil || m.draft.Dirty || m.draft.Sent {
		t.Fatal("dismissing runtime review kept or dispatched a mutation")
	}
}

func TestBoundRuntimeRecordHasNoSyntheticServiceID(t *testing.T) {
	binding := selectedOperatorTestContext("a")
	now, soon := time.Now().UTC().Format("2006-01-02T15:04:05.000Z"), time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z")
	op := api.OperatorOperation{Scope: api.OperatorRuntimeScope, OperationID: "operation", ActionID: api.OperatorStartAll,
		Targets: []string{"service"}, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: now, UpdatedAt: now, ExpiresAt: soon}
	record := api.OperatorSavedV3{Version: 3, OperationID: op.OperationID, Scope: op.Scope, ActionID: op.ActionID, Context: binding}
	raw, err := savedV3Bytes(record)
	if err != nil || strings.Contains(string(raw), "serviceId") {
		t.Fatal("fleet operation was not saved as runtime scope")
	}
	restored, err := api.DecodeOperatorSavedV3(raw)
	if err != nil || !restored.Matches(op) {
		t.Fatal("fleet operation could not be recovered by exact scope")
	}
	op.Scope, op.ServiceID = "", "service"
	if restored.Matches(op) {
		t.Fatal("service-scoped readback could replace a saved runtime operation")
	}
}

func TestFleetStopConfirmationFitsTerminalGutters(t *testing.T) {
	phrase := "confirm runtime-stop-all " + strings.Repeat("a", 32)
	m := operatorModel{width: 80, height: 24, draft: operatorDraft{
		Dirty: true,
		Preview: &api.OperatorPreview{Scope: api.OperatorRuntimeScope, ActionID: api.OperatorStopAll,
			Confirmation: api.OperatorConfirmation{Required: true, PhraseKey: &phrase}},
	}}
	if !strings.Contains(m.View(), phrase) {
		t.Fatal("80-column review lost part of the exact fleet confirmation phrase")
	}
}

func TestFleetStopReadbackFitsTerminalGutters(t *testing.T) {
	id := "mcp-operation-a1d20e0f-1da4-4ca1-8015-0a0e104bc30e"
	outcome := "succeeded"
	m := operatorModel{width: 80, height: 24, operation: &api.OperatorReadback{Operation: api.OperatorOperation{
		Scope: api.OperatorRuntimeScope, OperationID: id, ActionID: api.OperatorStopAll,
		Status: outcome, Phase: "completed", Outcome: &outcome, Targets: []string{"dependent", "dependency"},
	}}}
	view := m.View()
	for _, line := range []string{id, api.OperatorStopAll + " succeeded/completed", "dependent, dependency"} {
		if !strings.Contains(view, line) {
			t.Fatalf("80-column readback lost %q", line)
		}
	}
}

func TestStaleRecoveryDoesNotOfferReadyDoctor(t *testing.T) {
	revision := "definition"
	m := operatorModel{
		recovery: &api.OperatorRecovery{Doctor: api.OperatorDoctorCapability{
			Availability: api.OperatorAvailability{Supported: true, Available: true}, ExpectedRevision: &revision,
		}},
		recoveryHistory: operatorPageState[api.OperatorRecoveryRow]{Stale: true},
	}
	if view := strings.Join(m.recoveryRows(), "\n"); strings.Contains(view, "Run doctor · available") || !strings.Contains(view, "Run doctor · refresh required") {
		t.Fatal("stale recovery history advertised a ready doctor")
	}
	if m.bindDoctorDraft(&operatorDraft{}) {
		t.Fatal("stale recovery history could create a doctor draft")
	}
}
