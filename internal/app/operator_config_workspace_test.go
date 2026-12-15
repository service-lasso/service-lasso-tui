package app

import (
	"context"
	"encoding/json"
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func configWorkspaceFixture(t *testing.T) operatorModel {
	_, discovery, _ := terminalRefreshFixture(t)
	form := projectionForm()
	form.ServiceID = "root"
	model := operatorModel{ctx: context.Background(), epoch: 1, journey: "config", service: "root", focus: 1, width: 120, height: 36, row: 1, config: &form, binding: selectedOperatorTestContext("a"), discovery: &discovery, navigationParent: &operatorNavigationFrame{Journey: "overview", Row: 2}}
	model.acceptPageSelection(model.ticket())
	return model
}
func TestConfigTreeFieldEscapeRestoresExactSectionAndRow(t *testing.T) {
	model := configWorkspaceFixture(t)
	updated, command := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if command != nil || model.navigationLevel() != 3 || model.draft.Selector != "autostart" {
		t.Fatalf("field editor did not open: L%d %s", model.navigationLevel(), model.draft.Selector)
	}
	model.setEditorText("true")
	updated, command = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if command != nil || model.navigationLevel() != 2 || model.journey != "config" || model.configTab != 0 || model.row != 1 || len(model.stagedConfigOperations()) != 0 || model.draft.Sent {
		t.Fatal("Esc changed the section/selection or submitted an unstaged edit")
	}
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 1 || model.journey != "overview" || model.row != 2 {
		t.Fatal("second Esc did not restore the original Stack row")
	}
}
func TestConfigStageReturnAndTreeModifiedValue(t *testing.T) {
	model := configWorkspaceFixture(t)
	updated, _ := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	model.setEditorText("true")
	if !strings.Contains(model.navigationFooter(), "Enter review all changes") || !strings.Contains(model.navigationFooter(), "Alt+Enter stage and return") {
		t.Fatal("field footer lost the truthful distinct controls")
	}
	updated, command := model.Update(registryKey("alt+enter"))
	model = updated.(operatorModel)
	if command != nil || model.navigationLevel() != 2 || model.row != 1 || len(model.stagedConfigOperations()) != 1 || model.draft.Dirty {
		t.Fatal("stage return lost the field or operation")
	}
	visible := ansi.Strip(model.View())
	if !strings.Contains(visible, "true") || !strings.Contains(visible, "1 staged") || !strings.Contains(visible, "FIELD CONSTRAINTS") {
		t.Fatal("tree lost staged value/inspector")
	}
	updated, _ = model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if model.draft.Text != "true" || len(model.draft.ConfigOperations) != 1 {
		t.Fatal("reopening field lost staged input")
	}
}
func TestConfigWorkspaceRejectsDifferentRevisionAndActor(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.retainConfigOperations([]api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}})
	model.config.DefinitionRevision = "new-revision"
	if len(model.stagedConfigOperations()) != 0 {
		t.Fatal("staged operations crossed form revision")
	}
	model.config.DefinitionRevision = "definition"
	model.binding = selectedOperatorTestContext("b")
	if len(model.stagedConfigOperations()) != 0 {
		t.Fatal("staged operations crossed actor context")
	}
}
func TestConfigExternalOldResultDoesNotCloseNewTask(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.draft = model.newConfigDraft()
	model.setEditorText("unsent")
	model.navigationTaskOpen = true
	old := model.ticket()
	old.Request++
	command := model.acceptConfigExternal(configExternalResult{Owner: &old, Form: *model.config})
	if command != nil || !model.navigationTaskOpen || model.draft.Text != "unsent" {
		t.Fatal("unowned old external result changed another task")
	}
}

func TestConfigWorkspaceReviewIndependentOfReadonlySelectionAndGuardedQuit(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.config.Fields[0].Readonly = true
	model.row = 0
	model.retainConfigOperations([]api.OperatorConfigOperation{{Op: "set", Selector: "autostart", Value: json.RawMessage(`true`)}})
	if command := model.reviewConfigChanges(); command == nil || len(model.draft.ConfigOperations) != 1 || len(model.draft.Fields) != 0 {
		t.Fatal("readonly selected field blocked independent staged review")
	}
	model.loading = false
	model.draft = operatorDraft{}
	model.navigationTaskOpen = false
	updated, command := model.Update(registryKey("q"))
	model = updated.(operatorModel)
	if command != nil || !model.discardQuitReview {
		t.Fatal("staged unsent changes escaped guarded quit")
	}
	updated, command = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if command != nil || model.discardQuitReview || len(model.stagedConfigOperations()) != 1 {
		t.Fatal("declining quit lost staged changes")
	}
}

func TestExternalEditorPreservesUnprojectedStagedCollectionEdit(t *testing.T) {
	model := configWorkspaceFixture(t)
	ready := model.config.Availability
	value := json.RawMessage(`{"sourceHandle":"original-source","targetHandle":"original-target"}`)
	updated := json.RawMessage(`{"sourceHandle":"other-source","targetHandle":"other-target"}`)
	field := api.OperatorField{Selector: "config.templates[entry]", Type: "template_entry", Value: value, Constraints: json.RawMessage(`{"catalogRevision":"revision","maxEntries":128}`), Availability: ready}
	entry := api.OperatorCatalogEntry{Selector: field.Selector, Value: value, Availability: ready, EditTargets: []api.OperatorCatalogTarget{{TargetHandle: "original-target", SourceHandles: []string{"original-source"}, Availability: ready}, {TargetHandle: "other-target", SourceHandles: []string{"other-source"}, Availability: ready}}}
	model.config.Fields = append(model.config.Fields, field)
	model.config.Catalogs = []api.OperatorCatalog{{Selector: "config.templates", Type: "template_entry", Constraints: field.Constraints, CatalogRevision: "revision", Entries: []api.OperatorCatalogEntry{entry}, Slots: []api.OperatorCatalogSlot{}, Availability: ready}}
	operation := api.OperatorConfigOperation{Op: "set", Selector: field.Selector, Value: updated}
	if !model.config.ValidateOperations([]api.OperatorConfigOperation{operation}) {
		t.Fatal("collection fixture not admitted")
	}
	model.retainConfigOperations([]api.OperatorConfigOperation{operation})
	ticket := model.ticket()
	model.configExternal = &ticket
	model.navigationTaskOpen = true
	command := model.acceptConfigExternal(configExternalResult{Owner: &ticket, Form: *model.config, Operations: []api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}}})
	if command == nil || len(model.draft.ConfigOperations) != 2 || string(model.draft.ConfigOperations[0].Value) != string(updated) {
		t.Fatal("external scalar roundtrip erased the unprojected collection edit")
	}
}

func TestAcceptedConfigSubmissionRetiresOnlySubmittedStagedWorkspace(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.retainConfigOperations([]api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}})
	model.draft = model.newConfigDraft()
	ticket := model.ticket()
	model.draft.Sent = true
	model.draft.MutationTicket = &ticket
	model.draft.Preview = &api.OperatorPreview{ActionID: "config_patch", ServiceID: "root"}
	held := &terminalRefreshHeldStore{}
	model.store = fileOperationStore{path: "source-only-held-record", held: held}
	operation := api.OperatorOperation{OperationID: "operation", ActionID: "config_patch", ServiceID: "root", Targets: []string{"root"}, Status: "running", Phase: "executing", CorrelationID: "correlation", CreatedAt: "2026-12-15T02:00:00.000Z", UpdatedAt: "2026-12-15T02:00:00.000Z", ExpiresAt: "2099-12-15T02:00:00.000Z"}
	updated, _ := model.Update(operatorSubmitted{Epoch: model.epoch, Binding: model.binding, Ticket: ticket, Submission: api.OperatorSubmission{Kind: "accepted", Operation: operation}})
	model = updated.(operatorModel)
	if model.configWorkspace != nil || model.hasStagedConfig() || model.operation == nil || len(model.saved) == 0 {
		t.Fatal("accepted config remained an unsent staged draft or lost operation custody")
	}
}

func TestConfirmationRetryKeepsUnrelatedServerErrorAndReceipt(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.draft = model.newConfigDraft()
	expires := "2099-12-15T02:00:00.000Z"
	id := "confirmation"
	phrase := "confirm config-patch " + strings.Repeat("a", 32)
	model.draft.Preview = &api.OperatorPreview{PlanID: "plan", ServiceID: "root", ActionID: "config_patch", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Targets: []string{"root"}, Effects: []string{}, ExpiresAt: expires, Availability: model.config.Availability, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
	model.setEditorText("wrong")
	if model.submitPreview() != nil || model.draft.PhraseErrorPlan != "plan" {
		t.Fatal("wrong phrase did not remain local to its plan")
	}
	old := configHistoryOperationFixture()
	old.OperationID = "older-owned-receipt"
	old.Status = "succeeded"
	old.Phase = "completed"
	success := "succeeded"
	old.Outcome = &success
	receipt := &api.OperatorReadback{Operation: old}
	model.operation = receipt
	model.errorText = "Current server failure"
	model.custodyWarning = "Retained custody warning"
	model.setEditorText(phrase)
	if model.submitPreview() == nil || model.errorText != "Current server failure" || model.custodyWarning != "Retained custody warning" || model.operation != receipt {
		t.Fatal("valid retry cleared an unrelated failure/custody/receipt")
	}
}
func TestConfirmationErrorClearsOnlyTheSameOwnedPlan(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.draft = model.newConfigDraft()
	expires := "2099-12-15T02:00:00.000Z"
	id := "confirmation"
	phrase := "confirm config-patch " + strings.Repeat("a", 32)
	model.draft.Preview = &api.OperatorPreview{PlanID: "new-plan", ServiceID: "root", ActionID: "config_patch", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Targets: []string{"root"}, Effects: []string{}, ExpiresAt: expires, Availability: model.config.Availability, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
	model.draft.PhraseErrorPlan = "old-plan"
	model.errorText = "Enter the exact displayed confirmation phrase."
	model.setEditorText(phrase)
	if model.submitPreview() == nil || model.errorText == "" {
		t.Fatal("new plan silently cleared another owner's local error")
	}
}

func TestConfigReopenLoadsStagedUnsetInsteadOfOriginalValue(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.retainConfigOperations([]api.OperatorConfigOperation{{Op: "unset", Selector: "autostart"}})
	model.beginEdit()
	if model.draft.Text != "" || len(model.draft.Fields) != 1 || string(model.draft.Fields[0].Value) != "null" {
		t.Fatal("staged unset reopened as the old configured value")
	}
}
