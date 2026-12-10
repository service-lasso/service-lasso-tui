package api

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

func fleetWireFixture() (OperatorFleetAvailability, OperatorPreview, OperatorOperation) {
	now := time.Now().UTC().Format(operatorUTC)
	soon := time.Now().Add(time.Minute).UTC().Format(operatorUTC)
	phrase := "confirm runtime-start-all " + strings.Repeat("a", 32)
	revision, confirmation, unavailable := "runtime-revision", "confirm-id", "no_mutation_required"
	ready := OperatorAvailability{Supported: true, Available: true}
	blocked := OperatorAvailability{Supported: true, ReasonCode: &unavailable}
	capability := func(action string, a OperatorAvailability) OperatorCapability {
		return OperatorCapability{ID: action, Availability: a, RequiredProfile: "administrator", ConfirmationPolicy: "required",
			RequiredScopes: []string{"service-lasso:read", "service-lasso:runtime:admin"}, BindingRequirements: []string{"runtime_generation"}}
	}
	availability := OperatorFleetAvailability{RuntimeRevision: revision, Generation: "generation", ModelEpoch: "epoch", Availability: ready,
		Capabilities:     []OperatorCapability{capability(OperatorStartAll, ready), capability(OperatorStopAll, blocked)},
		MutationBindings: []OperatorMutationBinding{{OperatorStartAll, &revision, ready}, {OperatorStopAll, nil, blocked}}}
	preview := OperatorPreview{Scope: OperatorRuntimeScope, PlanID: "plan", ActionID: OperatorStartAll, ExpectedRevision: revision,
		Generation: "generation", ModelEpoch: "epoch", Targets: []string{"dependency", "dependent"}, Effects: []string{"start_runtime"},
		Availability: ready, Confirmation: OperatorConfirmation{Required: true, ID: &confirmation, PhraseKey: &phrase, ExpiresAt: &soon}, ExpiresAt: soon}
	op := OperatorOperation{Scope: OperatorRuntimeScope, OperationID: "operation", ActionID: OperatorStartAll,
		Targets: preview.Targets, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: now, UpdatedAt: now, ExpiresAt: soon}
	return availability, preview, op
}

func TestFleetScopeRejectsMixedServiceAndRuntimeAuthority(t *testing.T) {
	availability, preview, op := fleetWireFixture()
	if !availability.Admits(preview) || !operatorPreviewValid(preview) || !op.Valid() {
		t.Fatal("closed runtime fixtures rejected")
	}
	raw, err := json.Marshal(preview)
	if err != nil {
		t.Fatal(err)
	}
	for _, illegal := range []string{`"serviceId":""`, `"definitionRevision":""`, `"token":"private"`} {
		mixed := []byte("{" + illegal + "," + string(raw[1:]))
		if err := decodeOperator(mixed, &OperatorPreview{}, OperatorResponseBytes); err == nil {
			t.Fatalf("unexpected fleet preview field admitted: %s", illegal)
		}
	}
	other := op
	other.Scope = ""
	if other.Valid() || other.SameRoot(op) {
		t.Fatal("service-less service operation was admitted")
	}
	other = op
	other.Targets = []string{"dependent", "dependency"}
	if other.SameRoot(op) {
		t.Fatal("fleet readback admitted a reordered target roster")
	}
	op.ServiceID = "dependency"
	if op.Valid() {
		t.Fatal("runtime operation admitted a service ID")
	}
}

func TestFleetExecuteRechecksBindingAndUsesExactRuntimeBody(t *testing.T) {
	availability, preview, op := fleetWireFixture()
	binding := OperatorContext{
		InstanceBinding: "slrc_" + strings.Repeat("a", 64), WorkspaceBinding: "slrc_" + strings.Repeat("b", 64),
		ActorBinding: "slrc_" + strings.Repeat("c", 64), ClientBinding: "slrc_" + strings.Repeat("d", 64),
	}
	ctx := context.Background()
	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision,
		IdempotencyKey: strings.Repeat("k", 24), ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	var posted atomic.Int32
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var data any
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(map[string]any{"contractVersion": "service-lasso-durable-reconciliation-context.v1", "context": binding})
			return
		case "/api/operator/v2/runtime/availability":
			data = availability
		case "/api/operator/v2/runtime/execute":
			posted.Add(1)
			body, _ := io.ReadAll(r.Body)
			var got map[string]string
			if err := json.Unmarshal(body, &got); err != nil {
				t.Error(err)
			}
			want := map[string]string{"actionId": preview.ActionID, "planId": request.PlanID, "expectedRevision": request.ExpectedRevision,
				"idempotencyKey": request.IdempotencyKey, "confirmationId": *request.ConfirmationID, "confirmationResponse": *request.ConfirmationResponse}
			if !reflect.DeepEqual(want, got) || r.Method != http.MethodPost {
				t.Error("runtime execute request fields or method changed")
			}
			data = OperatorSubmission{Kind: "accepted", Operation: op}
		default:
			t.Error("unexpected request to " + r.URL.Path)
			http.NotFound(w, r)
			return
		}
		json.NewEncoder(w).Encode(OperatorEnvelope[any]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: time.Now().UTC().Format(operatorUTC), Data: data})
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}
	stale := preview
	stale.Generation = "stale"
	if _, err := client.OperatorExecute(ctx, request, stale, binding, OperatorExecutionSource{}); err == nil || posted.Load() != 0 {
		t.Fatal("stale generation dispatched a fleet mutation")
	}
	wrongConfirmation := request
	wrong := "wrong phrase"
	wrongConfirmation.ConfirmationResponse = &wrong
	if _, err := client.OperatorExecute(ctx, wrongConfirmation, preview, binding, OperatorExecutionSource{}); err == nil || posted.Load() != 0 {
		t.Fatal("incorrect confirmation dispatched a fleet mutation")
	}
	accepted, err := client.OperatorExecute(ctx, request, preview, binding, OperatorExecutionSource{})
	if err != nil || accepted.Operation.Scope != OperatorRuntimeScope || posted.Load() != 1 {
		t.Fatalf("valid fleet execution failed: %v", err)
	}
}

func TestRecoveryRowsRejectPrivateFieldsAndInventedPhases(t *testing.T) {
	const observed = `{"kind":"doctor","at":"2026-12-07T04:50:59.002Z","status":"succeeded","phase":null,"stepCount":1,"failedSteps":0,"blocked":false}`
	var row OperatorRecoveryRow
	if err := decodeOperator([]byte(observed), &row, OperatorResponseBytes); err != nil || !row.valid() {
		t.Fatal("redacted doctor event was unavailable")
	}
	leaked := []byte(`{"stdout":"private value",` + observed[1:])
	if err := decodeOperator(leaked, &row, OperatorResponseBytes); err == nil {
		t.Fatal("recovery row accepted a private payload")
	}
	row.Kind = "hook"
	phase := "postRestart"
	row.Phase = &phase
	if !row.valid() {
		t.Fatal("actual recovery hook phase rejected")
	}
	phase = "postStop"
	if row.valid() {
		t.Fatal("invented recovery phase was accepted")
	}
}

func TestDoctorPreviewDeclinesEvenAnEmptyInputObject(t *testing.T) {
	if operatorPreviewInput(OperatorDoctor, []byte("{}")) || !operatorPreviewInput(OperatorDoctor, nil) {
		t.Fatal("doctor preview must omit the input field")
	}
}

func TestFleetRateRefusalUsesClosedRetryableResponse(t *testing.T) {
	raw := []byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","error":{"code":"limit_exceeded","messageKey":"operator.error.limit_exceeded","retryability":"read_retry","fieldErrors":[]}}`)
	err := operatorResponseError(raw, http.StatusTooManyRequests, http.MethodGet, "/runtime/availability", nil)
	public, ok := err.(*OperatorPublicError)
	if !ok || public.Code != "limit_exceeded" || !strings.Contains(public.Error(), "request limit") {
		t.Fatal("Core's 429 refusal was not recognized")
	}
	raw = []byte(strings.ReplaceAll(string(raw), "read_retry", "new_preview"))
	if _, ok := operatorResponseError(raw, http.StatusTooManyRequests, http.MethodGet, "/runtime/availability", nil).(*OperatorPublicError); ok {
		t.Fatal("a different retry contract was admitted as a rate refusal")
	}
}

func fleetCapabilityFixture(action, profile, scope string) OperatorCapability {
	return OperatorCapability{ID: action, Availability: OperatorAvailability{Supported: true, Available: true},
		RequiredProfile: profile, ConfirmationPolicy: "required",
		RequiredScopes:      []string{"service-lasso:read", scope},
		BindingRequirements: []string{"graph_revision", "definition_revision", "runtime_generation", "model_epoch", "allocation_revision", "artifact_revision"}}
}

func fleetAvailabilityFixture(extended bool, startup *bool) OperatorFleetAvailability {
	revision := "runtime-revision"
	ready := OperatorAvailability{Supported: true, Available: true}
	actions := []struct {
		action, profile, scope string
	}{{OperatorStartAll, "administrator", "service-lasso:runtime:admin"}, {OperatorStopAll, "administrator", "service-lasso:runtime:admin"}}
	if extended {
		actions = append(actions, struct{ action, profile, scope string }{OperatorReload, "operator", "service-lasso:lifecycle:write"},
			struct{ action, profile, scope string }{OperatorSetAutostart, "maintainer", "service-lasso:config:write"})
	}
	value := OperatorFleetAvailability{RuntimeRevision: revision, Generation: "generation", ModelEpoch: "epoch", Availability: ready}
	for _, action := range actions {
		value.Capabilities = append(value.Capabilities, fleetCapabilityFixture(action.action, action.profile, action.scope))
		value.MutationBindings = append(value.MutationBindings, OperatorMutationBinding{ActionID: action.action, ExpectedRevision: &revision, Availability: ready})
	}
	if startup != nil {
		value.Startup = &OperatorFleetStartup{Autostart: *startup}
	}
	return value
}

func TestFleetAvailabilityDecoderAdmitsDefaultAndExtendedShapes(t *testing.T) {
	enabled, disabled := true, false
	for _, test := range []struct {
		name    string
		value   OperatorFleetAvailability
		startup *bool
		valid   bool
	}{
		{"default", fleetAvailabilityFixture(false, nil), nil, true},
		{"extended without startup", fleetAvailabilityFixture(true, nil), nil, true},
		{"extended with startup", fleetAvailabilityFixture(true, &enabled), &enabled, true},
		{"extended with disabled startup", fleetAvailabilityFixture(true, &disabled), &disabled, true},
		{"default cannot carry startup", fleetAvailabilityFixture(false, &enabled), &enabled, false},
	} {
		t.Run(test.name, func(t *testing.T) {
			raw, err := json.Marshal(test.value)
			if err != nil {
				t.Fatal(err)
			}
			var decoded OperatorFleetAvailability
			if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil {
				t.Fatal(err)
			}
			if decoded.valid() != test.valid {
				t.Fatalf("valid() = %v, want %v", decoded.valid(), test.valid)
			}
			if test.startup != nil && (decoded.Startup == nil || decoded.Startup.Autostart != *test.startup) {
				t.Fatal("startup.autostart was not decoded")
			}
		})
	}
}

func TestFleetAvailabilityRejectsUnknownExtendedCapability(t *testing.T) {
	value := fleetAvailabilityFixture(true, nil)
	value.Capabilities[2].ID = "runtime_explode"
	if value.valid() {
		t.Fatal("unknown runtime capability was admitted")
	}
	value = fleetAvailabilityFixture(true, nil)
	value.MutationBindings[3].ActionID = "runtime_explode"
	if value.valid() {
		t.Fatal("unknown runtime binding was admitted")
	}
}

func TestFleetAvailabilityFallsBackFromRejectedExtendedQuery(t *testing.T) {
	requests := []string{}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		requests = append(requests, r.URL.RawQuery)
		if r.URL.Query().Get("actions") == "extended" {
			w.WriteHeader(http.StatusBadRequest)
			json.NewEncoder(w).Encode(operatorErrorEnvelope{ContractVersion: OperatorContract, RequestID: "request",
				Error: operatorErrorBody{Code: "invalid_request", MessageKey: "operator.error.invalid_request", Retryability: "never", FieldErrors: []operatorFieldError{}}})
			return
		}
		json.NewEncoder(w).Encode(OperatorEnvelope[OperatorFleetAvailability]{ContractVersion: OperatorContract, RequestID: "request",
			GeneratedAt: time.Now().UTC().Format(operatorUTC), Data: fleetAvailabilityFixture(false, nil)})
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}
	value, err := client.OperatorFleetAvailability(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if value.Extended || len(value.Capabilities) != 2 || len(requests) != 2 || requests[0] != "actions=extended" || requests[1] != "" {
		t.Fatalf("fallback did not retain the default projection: %#v %#v", value, requests)
	}
}

func TestFleetAutostartPreviewSendsBoundToggleAndExecuteOmitsAutostart(t *testing.T) {
	revision, confirmation := "runtime-revision", "confirmation"
	soon := time.Now().Add(time.Minute).UTC().Format(operatorUTC)
	phrase := "confirm runtime-set-autostart " + strings.Repeat("a", 32)
	ready := OperatorAvailability{Supported: true, Available: true}
	preview := OperatorPreview{Scope: OperatorRuntimeScope, PlanID: "plan", ActionID: OperatorSetAutostart,
		ExpectedRevision: revision, Generation: "generation", ModelEpoch: "epoch", Targets: []string{},
		Effects: []string{"enable_autostart"}, Availability: ready,
		Confirmation: OperatorConfirmation{Required: true, ID: &confirmation, PhraseKey: &phrase, ExpiresAt: &soon}, ExpiresAt: soon}
	op := OperatorOperation{Scope: OperatorRuntimeScope, OperationID: "operation", ActionID: OperatorSetAutostart,
		Targets: []string{}, Status: "queued", Phase: "preflight", CorrelationID: "correlation",
		CreatedAt: time.Now().UTC().Format(operatorUTC), UpdatedAt: time.Now().UTC().Format(operatorUTC), ExpiresAt: soon}
	var previewBody, executeBody map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, _ := io.ReadAll(r.Body)
		switch r.URL.Path {
		case "/api/operator/v2/runtime/preview":
			json.Unmarshal(body, &previewBody)
			json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPreview]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: time.Now().UTC().Format(operatorUTC), Data: preview})
		case "/api/operator/v2/runtime/execute":
			json.Unmarshal(body, &executeBody)
			json.NewEncoder(w).Encode(OperatorEnvelope[OperatorSubmission]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: time.Now().UTC().Format(operatorUTC), Data: OperatorSubmission{Kind: "accepted", Operation: op}})
		default:
			t.Error("unexpected request to " + r.URL.Path)
			http.NotFound(w, r)
		}
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}
	desired := true
	if _, err := client.OperatorFleetPreview(context.Background(), OperatorSetAutostart, revision, "generation", "epoch", &desired); err != nil {
		t.Fatal(err)
	}
	if len(previewBody) != 3 || previewBody["actionId"] != OperatorSetAutostart || previewBody["expectedRevision"] != revision || previewBody["autostart"] != true {
		t.Fatalf("autostart preview body changed: %#v", previewBody)
	}
	if _, err := client.OperatorFleetPreview(context.Background(), OperatorReload, revision, "generation", "epoch", &desired); err == nil {
		t.Fatal("autostart was accepted for an unrelated runtime action")
	}
	if _, err := client.OperatorFleetPreview(context.Background(), OperatorSetAutostart, revision, "generation", "epoch", nil); err == nil {
		t.Fatal("autostart was omitted from its own preview")
	}
	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: revision, IdempotencyKey: strings.Repeat("k", 24),
		ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	if _, err := client.operatorFleetExecute(context.Background(), request, preview); err != nil {
		t.Fatal(err)
	}
	if len(executeBody) != 6 {
		t.Fatalf("execute body changed: %#v", executeBody)
	}
	if _, exists := executeBody["autostart"]; exists {
		t.Fatal("execute body carried preview-owned autostart")
	}
}
