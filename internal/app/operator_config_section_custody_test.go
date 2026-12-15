package app

import (
	"context"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Reducer source proof with typed read/submission messages and a held in-memory
// operation store. Real Core keyboard evidence remains a separate receipt.
func TestRootStartResultThenServiceSectionRetainsCustodyUntilX(t *testing.T) {
	for _, section := range []string{"l", "c"} {
		t.Run(section, func(t *testing.T) {
			model := dashboardTestModel()
			model.ctx = context.Background()
			model.row = 1
			model.service = ""
			model.acceptPageSelection(model.ticket())
			held := &terminalRefreshHeldStore{}
			model.store = fileOperationStore{path: "source-only-held-record", held: held}
			updated, _ := model.Update(registryKey("S"))
			model = updated.(operatorModel)
			if model.navigationLevel() != 2 || model.navigationItem != "Start service" || model.service != "demo-web" {
				t.Fatal("root Start did not retain the selected named L2 item")
			}
			availability := operatorReloadLifecycleFixture()
			availability.ServiceID = "demo-web"
			updated, _ = model.Update(operatorLoaded{Ticket: model.ticket(), Data: availability})
			model = updated.(operatorModel)
			updated, command := model.Update(registryKey("enter"))
			model = updated.(operatorModel)
			if command == nil || model.navigationLevel() != 3 || model.draft.Action != "service_start" {
				t.Fatal("named Start did not enter its guarded L3")
			}
			expires := "2099-12-15T02:00:00.000Z"
			id := "confirmation"
			phrase := "confirm service-start " + strings.Repeat("a", 32)
			preview := api.OperatorPreview{PlanID: "plan", ServiceID: "demo-web", ActionID: "service_start", DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch", Availability: availability.Availability, Targets: []string{"demo-web"}, Effects: []string{"start_runtime"}, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
			updated, _ = model.Update(operatorPreviewed{Ticket: model.ticket(), Preview: preview})
			model = updated.(operatorModel)
			model.setEditorText(phrase)
			if model.submitPreview() == nil {
				t.Fatal("exact typed Start phrase not admitted")
			}
			operation := api.OperatorOperation{OperationID: "operation", ServiceID: "demo-web", ActionID: "service_start", Targets: []string{"demo-web"}, Status: "running", Phase: "executing", CorrelationID: "correlation", CreatedAt: "2026-12-15T02:00:00.000Z", UpdatedAt: "2026-12-15T02:00:00.000Z", ExpiresAt: expires}
			updated, _ = model.Update(operatorSubmitted{Epoch: model.epoch, Binding: model.binding, Ticket: *model.draft.MutationTicket, Submission: api.OperatorSubmission{Kind: "accepted", Operation: operation}})
			model = updated.(operatorModel)
			success := "succeeded"
			operation.Status = "succeeded"
			operation.Phase = "completed"
			operation.Outcome = &success
			model.pollInFlight = true
			updated, _ = model.Update(operatorPoll{Epoch: model.epoch, Binding: model.binding, Sequence: model.pollRequest, ID: operation.OperationID, Readback: api.OperatorReadback{Operation: operation}})
			model = updated.(operatorModel)
			if model.operation == nil || !model.operation.Operation.CanClear() || len(model.saved) == 0 || len(held.raw) == 0 {
				t.Fatal("durable result lost its exact local record")
			}
			updated, _ = model.Update(registryKey("esc"))
			model = updated.(operatorModel)
			if model.navigationLevel() != 2 {
				t.Fatal("result Escape skipped L2")
			}
			saved := string(model.saved)
			updated, _ = model.Update(registryKey(section))
			model = updated.(operatorModel)
			journey := "logs"
			label := "Logs"
			if section == "c" {
				journey = "config"
				label = "Config"
			}
			if model.journey != journey || model.navigationItem != "" || model.navigationItemID != "" || model.operation == nil || string(model.saved) != saved || held.removed {
				t.Fatal("section kept stale shortcut presentation or discarded custody")
			}
			if !strings.Contains(model.navigationBreadcrumb(), label) || !model.navigationSectionCurrent(operatorSection{Key: section, Journey: journey}) {
				t.Fatal("section breadcrumb/tab disagrees")
			}
			var data any
			if journey == "config" {
				form := projectionForm()
				form.ServiceID = "demo-web"
				data = form
			} else {
				data = api.OperatorPage[api.OperatorLogRow]{SnapshotID: "logs", SourceRevision: "logs-revision", ExpiresAt: expires, Rows: []api.OperatorLogRow{{RowID: "line", ServiceID: "demo-web", RunID: "run", Stream: "stdout", Time: "2026-12-15T02:00:00.000Z", Text: "actual startup projection"}}}
			}
			updated, _ = model.Update(operatorLoaded{Ticket: model.ticket(), Data: data})
			model = updated.(operatorModel)
			body := strings.Join(model.rowLines(), "\n")
			if strings.Contains(body, "Start service") || journey == "config" && !strings.Contains(body, "autostart") || journey == "logs" && !strings.Contains(body, "actual startup projection") {
				t.Fatal("next section body still belongs to the shortcut")
			}
			if !strings.Contains(model.navigationFooter(), "x clear settled") {
				t.Fatal("settled custody clear gesture missing")
			}
			updated, _ = model.Update(registryKey("x"))
			model = updated.(operatorModel)
			if model.operation != nil || len(model.saved) != 0 || !held.removed {
				t.Fatal("actual x did not clear the owned settled record")
			}
			updated, _ = model.Update(registryKey("esc"))
			model = updated.(operatorModel)
			if model.navigationLevel() != 1 || model.journey != "overview" || model.row != 1 {
				t.Fatal("service section Escape lost the exact Stack parent row")
			}
		})
	}
}
