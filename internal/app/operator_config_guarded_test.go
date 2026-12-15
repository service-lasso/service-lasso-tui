package app

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Actual HTTP client source proof. Runtime/native evidence is recorded separately.
func TestConfigExternalGuardedPreviewConfirmationAndReadback(t *testing.T) {
	for _, outcome := range []string{"invalid", "decline", "wrong", "exact"} {
		t.Run(outcome, func(t *testing.T) {
			model := configWorkspaceFixture(t)
			model.row = 0
			model.store = fileOperationStore{path: "source-only-held-record", held: &terminalRefreshHeldStore{}}
			binding := model.binding
			form := *model.config
			previews, executes, readbacks := 0, 0, 0
			expires := "2099-12-15T02:00:00.000Z"
			confirmation := "confirmation"
			phrase := "confirm config-patch " + strings.Repeat("a", 32)
			ready := form.Availability
			preview := api.OperatorPreview{PlanID: "plan", ServiceID: "root", ActionID: "config_patch", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Availability: ready, Targets: []string{"root"}, Effects: []string{}, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &confirmation, PhraseKey: &phrase, ExpiresAt: &expires}}
			operation := api.OperatorOperation{OperationID: "operation", ServiceID: "root", ActionID: "config_patch", Targets: []string{"root"}, Status: "running", Phase: "executing", CorrelationID: "correlation", CreatedAt: "2026-12-15T02:00:00.000Z", UpdatedAt: "2026-12-15T02:00:00.000Z", ExpiresAt: expires}
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				write := func(value any) {
					json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T02:00:00.000Z", Data: value})
				}
				switch r.URL.Path {
				case "/api/operator/v2/reconciliation-context":
					json.NewEncoder(w).Encode(struct {
						ContractVersion string              `json:"contractVersion"`
						Context         api.OperatorContext `json:"context"`
					}{"service-lasso-durable-reconciliation-context.v1", binding})
				case "/api/operator/v2/services/root/config-form":
					write(form)
				case "/api/operator/v2/services/root":
					write(api.OperatorDetail{Summary: operatorJourneyService("root"), Provider: api.OperatorProvider{Role: "service", Availability: ready}, Dependencies: []api.OperatorEdge{}, Endpoints: []api.OperatorEndpoint{}, VariableMetadata: []api.OperatorVariable{}, SetupMetadata: []api.OperatorSetupStep{}, ActionMetadata: []api.OperatorAction{}})
				case "/api/operator/v2/services/root/config-preview":
					previews++
					var body struct {
						ExpectedRevision string                        `json:"expectedRevision"`
						Operations       []api.OperatorConfigOperation `json:"operations"`
					}
					if json.NewDecoder(r.Body).Decode(&body) != nil || body.ExpectedRevision != "definition" || len(body.Operations) != 1 || body.Operations[0].Selector != "enabled" || string(body.Operations[0].Value) != "true" {
						t.Error("external draft diverged from admitted field patch")
					}
					write(preview)
				case "/api/operator/v2/services/root/execute":
					executes++
					var request api.OperatorExecuteRequest
					if json.NewDecoder(r.Body).Decode(&request) != nil || request.ConfirmationResponse == nil || *request.ConfirmationResponse != phrase {
						t.Error("execute lost exact confirmation")
					}
					w.WriteHeader(202)
					write(api.OperatorSubmission{Kind: "accepted", Operation: operation})
				case "/api/operator/v2/operations/operation":
					readbacks++
					completed := operation
					completed.Status = "succeeded"
					completed.Phase = "completed"
					success := "succeeded"
					completed.Outcome = &success
					write(api.OperatorReadback{Operation: completed})
				default:
					t.Errorf("unexpected request %s %s", r.Method, r.URL.Path)
					w.WriteHeader(404)
				}
			}))
			defer server.Close()
			client, err := api.NewClient(server.URL, server.Client(), "fixture-token")
			if err != nil {
				t.Fatal(err)
			}
			model.client = client
			document := []byte("enabled: true\nautostart: false\n")
			if outcome == "invalid" {
				document = []byte("enabled: invalid\nautostart: false\n")
			}
			operations, parseErr := configProjectionOperations(form, document)
			ticket := model.ticket()
			model.configExternal = &ticket
			model.navigationTaskOpen = true
			command := model.acceptConfigExternal(configExternalResult{Owner: &ticket, Form: form, Operations: operations, Err: parseErr})
			if outcome == "invalid" {
				if command != nil || previews != 0 || executes != 0 || model.errorText == "" {
					t.Fatal("invalid YAML reached HTTP")
				}
				return
			}
			if command == nil {
				t.Fatal("valid editor result did not request preview")
			}
			reply := command().(operatorPreviewed)
			if reply.Err != nil {
				t.Fatal(reply.Err)
			}
			updated, _ := model.update(reply)
			model = updated.(operatorModel)
			if previews != 1 || model.draft.Preview == nil || executes != 0 {
				t.Fatal("preview either executed or was not retained")
			}
			if outcome == "decline" {
				model.editKey(registryKey("esc"))
				if model.draft.Sent || executes != 0 {
					t.Fatal("decline executed")
				}
				return
			}
			model.setEditorText("wrong")
			if model.submitPreview() != nil || executes != 0 {
				t.Fatal("wrong phrase executed")
			}
			if outcome == "wrong" {
				return
			}
			model.setEditorText(phrase)
			command = model.submitPreview()
			if command == nil {
				t.Fatal("exact phrase rejected")
			}
			if model.errorText != "" {
				t.Fatal("valid retry retained stale wrong-phrase error")
			}
			submitted := command().(operatorSubmitted)
			if submitted.Err != nil || executes != 1 {
				t.Fatalf("execute=%d err=%v", executes, submitted.Err)
			}
			if model.submitPreview() != nil || executes != 1 {
				t.Fatal("duplicate execute admitted")
			}
			updated, _ = model.update(submitted)
			model = updated.(operatorModel)
			if model.errorText != "" || model.operation == nil || model.operation.Operation.Status != "running" {
				t.Fatal("valid retry pending state retained wrong-phrase error")
			}
			readback, err := readOperatorOwn(model.ctx, client, binding, submitted.Submission.Operation)
			if err != nil || readbacks != 1 || readback.Operation.Outcome == nil || *readback.Operation.Outcome != "succeeded" {
				t.Fatalf("durable readback count=%d err=%v", readbacks, err)
			}
			model.pollInFlight = true
			updated, _ = model.update(operatorPoll{Epoch: model.epoch, Binding: binding, Sequence: model.pollRequest, ID: readback.Operation.OperationID, Readback: readback})
			model = updated.(operatorModel)
			if model.errorText != "" || model.operation.Operation.Outcome == nil {
				t.Fatal("valid retry durable success restored the stale local error")
			}
		})
	}
}
