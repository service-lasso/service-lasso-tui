package api

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"
)

func removalCategories(available bool) []OperatorRemovalCategory {
	disposition := "unknown"
	if available {
		disposition = "eligible_remove"
	}
	return []OperatorRemovalCategory{
		{Code: "runtime_artifacts", Disposition: disposition},
		{Code: "config", Disposition: "retain"},
		{Code: "userdata", Disposition: "retain"},
		{Code: "backups", Disposition: "retain"},
		{Code: "logs", Disposition: "retain"},
		{Code: "private_recovery", Disposition: "retain"},
	}
}

func removalFormFixture(reason *string, expected *string) OperatorRemovalForm {
	return OperatorRemovalForm{
		ServiceID: "removable", DefinitionRevision: "definition", Generation: "generation",
		Categories:       removalCategories(reason == nil),
		Availability:     OperatorAvailability{Supported: true, Available: reason == nil, ReasonCode: reason},
		ExpectedRevision: expected,
	}
}

func servicePreviewFixture(action string, effects []string) OperatorPreview {
	confirmation, phrase := "confirmation", "confirm "+strings.ReplaceAll(action, "_", "-")+" "+strings.Repeat("a", 32)
	expires := "2099-10-08T00:00:00.000Z"
	return OperatorPreview{
		PlanID: "plan", ServiceID: "removable", ActionID: action, DefinitionRevision: "definition",
		ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch",
		Targets: []string{"removable"}, Effects: effects, Availability: OperatorAvailability{Supported: true, Available: true},
		Confirmation: OperatorConfirmation{Required: true, ID: &confirmation, PhraseKey: &phrase, ExpiresAt: &expires},
		ExpiresAt:    expires,
	}
}

func acceptedOperationFixture(action string) OperatorOperation {
	return OperatorOperation{
		OperationID: "operation", ServiceID: "removable", ActionID: action, Targets: []string{"removable"},
		Status: "queued", Phase: "preflight", CorrelationID: "correlation",
		CreatedAt: "2026-10-08T00:00:00.000Z", UpdatedAt: "2026-10-08T00:00:00.000Z", ExpiresAt: "2099-10-08T00:00:00.000Z",
	}
}

func writeOperatorData(t *testing.T, w http.ResponseWriter, data any) {
	t.Helper()
	_ = json.NewEncoder(w).Encode(OperatorEnvelope[any]{
		ContractVersion: OperatorContract, RequestID: "request",
		GeneratedAt: "2026-10-08T00:00:00.000Z", Data: data,
	})
}

func TestRemovalFormDecodesClosedAvailabilityAndRejectsPrivateFields(t *testing.T) {
	expected := "service-removal-revision"
	available := removalFormFixture(nil, &expected)
	if raw, err := json.Marshal(available); err != nil {
		t.Fatal(err)
	} else {
		var decoded OperatorRemovalForm
		if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil {
			t.Fatalf("valid available removal form rejected: %v", err)
		}
	}

	for _, reason := range []string{"service_running", "service_protected", "service_has_dependents", "platform_unsupported", "source_unavailable", "permission_denied"} {
		t.Run(reason, func(t *testing.T) {
			code := reason
			form := removalFormFixture(&code, nil)
			raw, err := json.Marshal(form)
			if err != nil {
				t.Fatal(err)
			}
			var decoded OperatorRemovalForm
			if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil {
				t.Fatalf("unavailable removal reason %s rejected: %v", reason, err)
			}
			if decoded.Availability.ReasonCode == nil || *decoded.Availability.ReasonCode != reason {
				t.Fatal("removal reason changed")
			}
			if decoded.Categories[0].Disposition != "unknown" {
				t.Fatal("unavailable removal advertised an eligible artifact")
			}
		})
	}

	raw, err := json.Marshal(available)
	if err != nil {
		t.Fatal(err)
	}
	private := append([]byte(nil), raw[:len(raw)-1]...)
	private = append(private, []byte(`,"retainedPath":"/private/services/removable"}`)...)
	var decoded OperatorRemovalForm
	if err := decodeOperator(private, &decoded, OperatorResponseBytes); err == nil {
		t.Fatal("private removal form field was admitted")
	}

	unknown := "sensitive_internal_reason"
	if (OperatorAvailability{Supported: true, ReasonCode: &unknown}).Valid() {
		t.Fatal("unknown removal reason was admitted")
	}
}

func TestRemovalPreviewRequestSendsOnlyAcceptedFields(t *testing.T) {
	preview := servicePreviewFixture("service_remove_retain_data", []string{"detach_registration", "remove_eligible_artifact", "retain_data", "retain_recovery"})
	var body map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/operator/v2/services/removable/preview" {
			t.Error("unexpected removal preview route")
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		raw, _ := io.ReadAll(r.Body)
		if err := json.Unmarshal(raw, &body); err != nil {
			t.Error(err)
		}
		writeOperatorData(t, w, preview)
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}

	got, err := client.OperatorPreview(context.Background(), OperatorPreviewRequest{
		ServiceID: "removable", ActionID: "service_remove_retain_data",
		DefinitionRevision: "definition", ExpectedRevision: "revision",
		Input: json.RawMessage(`{"retainData":true}`),
	})
	if err != nil {
		t.Fatal(err)
	}
	if !operatorPreviewValid(got) {
		t.Fatal("removal preview response was not valid")
	}
	want := map[string]any{
		"actionId": "service_remove_retain_data", "definitionRevision": "definition",
		"expectedRevision": "revision", "input": map[string]any{"retainData": true},
	}
	if !reflect.DeepEqual(body, want) {
		t.Fatalf("removal preview request fields changed: %v", body)
	}

	for _, input := range []string{`{"retainData":false}`, `{"retainData":true,"retainedPath":"/private"}`, `{}`, `{"retainData":true,"extra":1}`} {
		if ok, _ := operatorPreviewInputCause("service_remove_retain_data", []byte(input)); ok {
			t.Fatalf("removal preview input %s was admitted", input)
		}
	}
}

func TestReloadAvailabilityAcceptsSupportedCapability(t *testing.T) {
	ready := OperatorAvailability{Supported: true, Available: true}
	blockedReason := "dependency_blocked"
	blocked := OperatorAvailability{Supported: true, ReasonCode: &blockedReason}
	definition, generation, epoch, revision := "definition", "generation", "epoch", "revision"
	ids := []string{"service_install", "service_configure", "service_start", "service_stop", "service_restart", "update_check", "update_download", "service_reload"}
	form := OperatorLifecycleAvailability{
		ServiceID: "removable", DefinitionRevision: &definition, Generation: &generation, ModelEpoch: &epoch, Availability: ready,
		Capabilities: []OperatorCapability{}, MutationBindings: []OperatorMutationBinding{},
	}
	for _, id := range ids {
		availability, expected := ready, &revision
		if id == "service_reload" {
			availability, expected = blocked, nil
		}
		form.Capabilities = append(form.Capabilities, OperatorCapability{ID: id, Availability: availability,
			RequiredProfile: "operator", RequiredScopes: []string{"service-lasso:read", "service-lasso:lifecycle:write"},
			ConfirmationPolicy: "required", BindingRequirements: []string{"definition_revision", "runtime_generation", "model_epoch"}})
		form.MutationBindings = append(form.MutationBindings, OperatorMutationBinding{ActionID: id, Availability: availability, ExpectedRevision: expected})
	}
	if !form.Valid() {
		t.Fatal("supported reload availability fixture rejected")
	}
	raw, err := json.Marshal(form)
	if err != nil {
		t.Fatal(err)
	}
	var decoded OperatorLifecycleAvailability
	if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil || !decoded.Valid() {
		t.Fatalf("supported reload availability decode failed: %v", err)
	}

	for index := range form.Capabilities {
		if form.Capabilities[index].ID == "service_reload" {
			form.Capabilities[index].Availability = ready
			form.MutationBindings[index].Availability = ready
			form.MutationBindings[index].ExpectedRevision = &revision
		}
	}
	preview := servicePreviewFixture("service_reload", []string{"reload_runtime"})
	if !form.Admits(preview) || !operatorPreviewValid(preview) {
		t.Fatal("available reload binding did not admit its preview")
	}

	raw, _ = json.Marshal(form)
	private := append([]byte(nil), raw[:len(raw)-1]...)
	private = append(private, []byte(`,"privateCommand":"/private/bin"}`)...)
	if err := decodeOperator(private, &decoded, OperatorResponseBytes); err == nil {
		t.Fatal("private reload availability field was admitted")
	}
}

func TestRemovalExecuteSendsExactSensitiveBody(t *testing.T) {
	preview := servicePreviewFixture("service_remove_retain_data", []string{"detach_registration", "remove_eligible_artifact", "retain_data", "retain_recovery"})
	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision,
		IdempotencyKey: strings.Repeat("k", 24), ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	var body map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost || r.URL.Path != "/api/operator/v2/services/removable/execute" {
			t.Error("unexpected removal execute route")
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		raw, _ := io.ReadAll(r.Body)
		if err := json.Unmarshal(raw, &body); err != nil {
			t.Error(err)
		}
		writeOperatorData(t, w, OperatorSubmission{Kind: "accepted", Operation: acceptedOperationFixture("service_remove_retain_data")})
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}

	if _, err := client.operatorExecute(context.Background(), request, preview); err != nil {
		t.Fatal(err)
	}
	want := map[string]any{
		"actionId": "service_remove_retain_data", "planId": preview.PlanID, "expectedRevision": preview.ExpectedRevision,
		"idempotencyKey": request.IdempotencyKey, "confirmationId": *request.ConfirmationID,
		"confirmationResponse": *request.ConfirmationResponse, "confirm": true,
	}
	if !reflect.DeepEqual(body, want) {
		t.Fatalf("removal execute request fields changed: %v", body)
	}
}

func TestReloadPreviewAndExecuteUseExactLifecycleFields(t *testing.T) {
	preview := servicePreviewFixture("service_reload", []string{"reload_runtime"})
	var previewBody map[string]any
	var executeBody map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		raw, _ := io.ReadAll(r.Body)
		switch r.URL.Path {
		case "/api/operator/v2/services/removable/preview":
			if err := json.Unmarshal(raw, &previewBody); err != nil {
				t.Error(err)
			}
			writeOperatorData(t, w, preview)
		case "/api/operator/v2/services/removable/execute":
			if err := json.Unmarshal(raw, &executeBody); err != nil {
				t.Error(err)
			}
			writeOperatorData(t, w, OperatorSubmission{Kind: "accepted", Operation: acceptedOperationFixture("service_reload")})
		default:
			t.Error("unexpected reload route")
			w.WriteHeader(http.StatusBadRequest)
		}
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}

	if _, err := client.OperatorPreview(context.Background(), OperatorPreviewRequest{
		ServiceID: "removable", ActionID: "service_reload",
		DefinitionRevision: "definition", ExpectedRevision: "revision",
	}); err != nil {
		t.Fatal(err)
	}
	wantPreview := map[string]any{
		"actionId": "service_reload", "definitionRevision": "definition", "expectedRevision": "revision",
	}
	if !reflect.DeepEqual(previewBody, wantPreview) {
		t.Fatalf("reload preview request fields changed: %v", previewBody)
	}

	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision,
		IdempotencyKey: strings.Repeat("r", 24), ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	if _, err := client.operatorExecute(context.Background(), request, preview); err != nil {
		t.Fatal(err)
	}
	wantExecute := map[string]any{
		"planId": preview.PlanID, "expectedRevision": preview.ExpectedRevision, "idempotencyKey": request.IdempotencyKey,
		"confirmationId": *request.ConfirmationID, "confirmationResponse": *request.ConfirmationResponse,
	}
	if !reflect.DeepEqual(executeBody, wantExecute) {
		t.Fatalf("reload execute request fields changed: %v", executeBody)
	}
}

func TestRemovalExecuteRequiresConfirmationBinding(t *testing.T) {
	preview := servicePreviewFixture("service_remove_retain_data", []string{"detach_registration", "remove_eligible_artifact", "retain_data", "retain_recovery"})
	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision, IdempotencyKey: strings.Repeat("k", 24)}
	dispatched := false
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		dispatched = true
		w.WriteHeader(http.StatusInternalServerError)
	}))
	defer server.Close()
	client := &Client{baseURL: server.URL, http: server.Client()}
	if _, err := client.operatorExecute(context.Background(), request, preview); err == nil || dispatched {
		t.Fatal("removal executed without its confirmation binding")
	}
}

func TestRemovalAndReloadResponseDecodingRejectsPrivateFields(t *testing.T) {
	for _, preview := range []OperatorPreview{
		servicePreviewFixture("service_remove_retain_data", []string{"detach_registration", "remove_eligible_artifact", "retain_data", "retain_recovery"}),
		servicePreviewFixture("service_reload", []string{"reload_runtime"}),
	} {
		if !operatorPreviewValid(preview) {
			t.Fatalf("valid %s preview fixture rejected", preview.ActionID)
		}
		raw, err := json.Marshal(preview)
		if err != nil {
			t.Fatal(err)
		}
		private := append([]byte(nil), raw[:len(raw)-1]...)
		private = append(private, []byte(`,"privateCommand":"/private/bin"}`)...)
		var decoded OperatorPreview
		if err := decodeOperator(private, &decoded, OperatorResponseBytes); err == nil {
			t.Fatalf("private %s preview field was admitted", preview.ActionID)
		}
	}
	operation := acceptedOperationFixture("service_reload")
	if !operation.Valid() {
		t.Fatal("reload durable operation fixture rejected")
	}
}
