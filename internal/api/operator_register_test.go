package api

import (
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"
	"time"
)

const registerRepo = "service-lasso/lasso-node"

func registerAllowlistFixture() []OperatorRegisterAllowlistEntry {
	return []OperatorRegisterAllowlistEntry{{Repo: registerRepo}, {Repo: "service-lasso/lasso-python"}}
}

func registerAvailabilityFixture() OperatorRegisterAvailability {
	return OperatorRegisterAvailability{
		Availability:     OperatorAvailability{Supported: true, Available: true},
		ExpectedRevision: "register-revision",
		Allowlist:        registerAllowlistFixture(),
	}
}

func registerSelectionFixture() OperatorRegisterSelection {
	return OperatorRegisterSelection{
		Repo: registerRepo, Tag: "v1.0.0", ExpectedCommit: strings.Repeat("b", 40),
		ExpectedManifestSha256: strings.Repeat("a", 64), TargetServiceID: "register-service",
	}
}

func registerPreviewFixture() OperatorRegisterPreview {
	soon := time.Now().Add(time.Minute).UTC().Format(operatorUTC)
	phrase := "confirm service-install " + strings.Repeat("a", 32)
	id := "confirmation"
	return OperatorRegisterPreview{
		PlanID: "register-plan", ExpectedRevision: "register-revision",
		Selection:    registerSelectionFixture(),
		Confirmation: OperatorRegisterConfirmation{Required: true, ID: &id, PhraseKey: &phrase},
		ExpiresAt:    soon,
	}
}

func TestOperatorRegisterDecodesClosedAvailabilityAndPreview(t *testing.T) {
	raw, err := json.Marshal(registerAvailabilityFixture())
	if err != nil {
		t.Fatal(err)
	}
	var availability OperatorRegisterAvailability
	if err := decodeOperator(raw, &availability, OperatorResponseBytes); err != nil || !operatorRegisterAvailabilityValid(availability) {
		t.Fatalf("valid registration availability rejected: %v", err)
	}
	raw, err = json.Marshal(registerPreviewFixture())
	if err != nil {
		t.Fatal(err)
	}
	var preview OperatorRegisterPreview
	if err := decodeOperator(raw, &preview, OperatorResponseBytes); err != nil || !operatorRegisterPreviewValid(preview) {
		t.Fatalf("valid registration preview rejected: %v", err)
	}
}

func TestOperatorRegisterRejectsPrivateAndMalformedFields(t *testing.T) {
	availability, _ := json.Marshal(registerAvailabilityFixture())
	preview, _ := json.Marshal(registerPreviewFixture())
	availabilityCases := map[string]string{
		"private download url": strings.TrimSuffix(string(availability), "}") + `,"downloadUrl":"https://private.invalid/archive"}`,
		"private path":         strings.TrimSuffix(string(availability), "}") + `,"targetPath":"/private/services"}`,
		"bad repo":             strings.Replace(string(availability), registerRepo, "invalid", 1),
		"duplicate repo":       strings.Replace(string(availability), `{"repo":"service-lasso/lasso-python"}`, `{"repo":"service-lasso/lasso-node"}`, 1),
	}
	for name, raw := range availabilityCases {
		t.Run("availability "+name, func(t *testing.T) {
			var decoded OperatorRegisterAvailability
			if decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes) == nil && operatorRegisterAvailabilityValid(decoded) {
				t.Fatal("invalid registration availability was accepted")
			}
		})
	}
	previewCases := map[string]string{
		"bad phrase":      strings.Replace(string(preview), strings.Repeat("a", 32), strings.Repeat("z", 32), 1),
		"bad commit":      strings.Replace(string(preview), strings.Repeat("b", 40), "short", 1),
		"bad sha":         strings.Replace(string(preview), strings.Repeat("a", 64), "short", 1),
		"private archive": strings.TrimSuffix(string(preview), "}") + `,"downloadUrl":"https://private.invalid/archive"}`,
		"extra field":     strings.TrimSuffix(string(preview), "}") + `,"token":"private"}`,
	}
	for name, raw := range previewCases {
		t.Run("preview "+name, func(t *testing.T) {
			var decoded OperatorRegisterPreview
			if decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes) == nil && operatorRegisterPreviewValid(decoded) {
				t.Fatal("invalid registration preview was accepted")
			}
		})
	}
}

func TestOperatorRegisterReadsAvailabilityAndBindsPreview(t *testing.T) {
	now := time.Now().UTC()
	availability, _ := json.Marshal(registerAvailabilityFixture())
	preview, _ := json.Marshal(registerPreviewFixture())
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var data any
		switch r.URL.Path {
		case "/api/operator/v2/register/availability":
			if r.Method != http.MethodGet {
				t.Error("availability used an unexpected method")
			}
			data = json.RawMessage(availability)
		case "/api/operator/v2/register/preview":
			body, _ := io.ReadAll(r.Body)
			var got map[string]string
			if err := json.Unmarshal(body, &got); err != nil {
				t.Error(err)
			}
			want := map[string]string{
				"expectedRevision": "register-revision", "repo": registerRepo, "tag": "v1.0.0",
				"expectedCommit": strings.Repeat("b", 40), "expectedManifestSha256": strings.Repeat("a", 64),
			}
			if r.Method != http.MethodPost || !reflect.DeepEqual(want, got) {
				t.Error("registration preview body or method changed")
			}
			data = json.RawMessage(preview)
		default:
			t.Error("unexpected registration request " + r.URL.Path)
			http.NotFound(w, r)
			return
		}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[any]{ContractVersion: OperatorContract, RequestID: "request",
			GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	gotAvailability, err := client.OperatorRegisterAvailability(context.Background())
	if err != nil || gotAvailability.ExpectedRevision != "register-revision" || !OperatorRegisterAllowlistContains(gotAvailability, registerRepo) {
		t.Fatalf("availability rejected: %v", err)
	}
	request := OperatorRegisterPreviewRequest{
		ExpectedRevision: gotAvailability.ExpectedRevision, Repo: registerRepo, Tag: "v1.0.0",
		ExpectedCommit: strings.Repeat("b", 40), ExpectedManifestSha256: strings.Repeat("a", 64),
	}
	if _, err := client.OperatorRegisterPreview(context.Background(), request); err != nil {
		t.Fatalf("preview rejected: %v", err)
	}
	request.ExpectedCommit = "short"
	if _, err := client.OperatorRegisterPreview(context.Background(), request); err == nil {
		t.Fatal("preview accepted a malformed commit")
	}
}

func TestOperatorRegisterExecutePostsExactConfirmedBody(t *testing.T) {
	now := time.Now().UTC()
	preview := registerPreviewFixture()
	soon := preview.ExpiresAt
	operation := OperatorOperation{OperationID: "sro_" + strings.Repeat("a", 32), ActionID: "service_registration",
		ServiceID: "register-service", Targets: []string{"register-service"}, Status: "running", Phase: "executing",
		CorrelationID: "service-registration-operation", CreatedAt: now.Format(operatorUTC), UpdatedAt: now.Format(operatorUTC), ExpiresAt: soon}
	posted := 0
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		posted++
		if r.URL.Path != "/api/operator/v2/register/execute" || r.Method != http.MethodPost {
			t.Error("registration execute used an unexpected route")
		}
		body, _ := io.ReadAll(r.Body)
		var got map[string]string
		if err := json.Unmarshal(body, &got); err != nil {
			t.Error(err)
		}
		want := map[string]string{
			"planId": "register-plan", "expectedRevision": "register-revision", "idempotencyKey": strings.Repeat("k", 24),
			"confirmationId": "confirmation", "confirmationResponse": *preview.Confirmation.PhraseKey,
		}
		if !reflect.DeepEqual(want, got) {
			t.Error("registration execute body changed")
		}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorSubmission]{ContractVersion: OperatorContract, RequestID: "request",
			GeneratedAt: now.Format(operatorUTC), Data: OperatorSubmission{Kind: "accepted", Operation: operation}})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	request := OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision,
		IdempotencyKey: strings.Repeat("k", 24), ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	wrong := "wrong phrase"
	rejected := request
	rejected.ConfirmationResponse = &wrong
	if _, err := client.OperatorRegisterExecute(context.Background(), rejected, preview); err == nil || posted != 0 {
		t.Fatal("registration execute accepted an incorrect confirmation")
	}
	submission, err := client.OperatorRegisterExecute(context.Background(), request, preview)
	if err != nil || submission.Kind != "accepted" || submission.Operation.ServiceID != "register-service" || posted != 1 {
		t.Fatalf("registration execute failed: %v", err)
	}
	var decoded OperatorOperation
	if raw, _ := json.Marshal(operation); decodeOperator(raw, &decoded, OperatorResponseBytes) != nil || !decoded.Valid() {
		t.Fatal("registration operation did not satisfy the closed operation contract")
	}
}

func TestOperatorRegisterOperationReadbackAcceptsSROIdentity(t *testing.T) {
	now := time.Now().UTC()
	operation := OperatorOperation{OperationID: "sro_" + strings.Repeat("a", 32), ActionID: "service_registration",
		ServiceID: "register-service", Targets: []string{"register-service"}, Status: "succeeded", Phase: "completed",
		CorrelationID: "service-registration-operation", CreatedAt: now.Format(operatorUTC), UpdatedAt: now.Format(operatorUTC),
		ExpiresAt: now.Add(time.Hour).Format(operatorUTC)}
	outcome := "succeeded"
	operation.Outcome = &outcome
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/operator/v2/operations/"+operation.OperationID {
			t.Error("operation readback used an unexpected route")
		}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorReadback]{ContractVersion: OperatorContract, RequestID: "request",
			GeneratedAt: now.Format(operatorUTC), Data: OperatorReadback{Operation: operation}})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	readback, err := client.OperatorOperation(context.Background(), operation.OperationID)
	if err != nil || readback.Operation.ActionID != "service_registration" || readback.Operation.Status != "succeeded" {
		t.Fatalf("registration operation readback failed: %v", err)
	}
}

func TestOperatorRegisterAvailabilityMapsUnsupportedCore(t *testing.T) {
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusNotFound)
		_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"not_found","messageKey":"operator.error.not_found","retryability":"never","fieldErrors":[]}}`))
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	_, err := client.OperatorRegisterAvailability(context.Background())
	var public *OperatorPublicError
	if !errors.As(err, &public) || public.Code != "unsupported_capability" {
		t.Fatalf("404 availability was not classified as unsupported: %v", err)
	}
}
