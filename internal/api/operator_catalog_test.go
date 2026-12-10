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

const catalogListFixture = `{"rowId":"different-package","packageId":"different-package","displayName":"Catalog service","category":"databases","approved":true,"installed":false,"serviceId":null,"installedVersion":null}`
const catalogInstalledFixture = `{"rowId":"different-package","packageId":"different-package","displayName":"Catalog service","category":"databases","approved":true,"installed":true,"serviceId":"catalog-service","installedVersion":"1.0.0"}`

func catalogSelectionFixture() OperatorCatalogSelection {
	return OperatorCatalogSelection{
		PackageID: "different-package", Version: "v1", AssetName: "service.zip",
		Source: "fixture/fixture", SHA256: strings.Repeat("a", 64),
		ServiceID: "catalog-service", ServiceVersion: "1.0.0",
	}
}

func catalogAvailabilityFixture() OperatorCatalogAvailability {
	return OperatorCatalogAvailability{
		ActionID: "service_install", ExpectedRevision: "catalog-revision",
		Selection:          catalogSelectionFixture(),
		Availability:       OperatorAvailability{Supported: true, Available: true},
		ConfirmationPolicy: "required",
	}
}

func catalogPreviewFixture() OperatorCatalogPreview {
	soon := time.Now().Add(time.Minute).UTC().Format(operatorUTC)
	phrase := "confirm service-install " + strings.Repeat("a", 32)
	id := "confirmation"
	return OperatorCatalogPreview{
		Scope: "catalog", ActionID: "service_install", PlanID: "plan", ExpectedRevision: "catalog-revision",
		Generation: "generation", Selection: catalogSelectionFixture(), Targets: []string{"catalog-service"},
		Effects:      []string{"catalog_install"},
		Confirmation: OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &soon},
		ExpiresAt:    soon,
	}
}

func TestOperatorCatalogDecodesClosedRows(t *testing.T) {
	row, ok := operatorCatalogRow(json.RawMessage(catalogListFixture))
	if !ok || row.Installed || row.ServiceID != nil || !row.Approved {
		t.Fatal("valid not-installed catalog row was rejected")
	}
	installed, ok := operatorCatalogRow(json.RawMessage(catalogInstalledFixture))
	if !ok || !installed.Installed || installed.ServiceID == nil || *installed.ServiceID != "catalog-service" {
		t.Fatal("valid installed catalog row was rejected")
	}
	if raw, err := json.Marshal(catalogAvailabilityFixture()); err != nil {
		t.Fatal(err)
	} else {
		var decoded OperatorCatalogAvailability
		if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil || !operatorCatalogAvailabilityValid(decoded) {
			t.Fatalf("valid availability rejected: %v", err)
		}
	}
	if raw, err := json.Marshal(catalogPreviewFixture()); err != nil {
		t.Fatal(err)
	} else {
		var decoded OperatorCatalogPreview
		if err := decodeOperator(raw, &decoded, OperatorResponseBytes); err != nil || !operatorCatalogPreviewValid(decoded) {
			t.Fatalf("valid preview rejected: %v", err)
		}
	}
}

func TestOperatorCatalogRejectsPrivateAndMalformedFields(t *testing.T) {
	preview, _ := json.Marshal(catalogPreviewFixture())
	rowCases := map[string]string{
		"private download url": strings.TrimSuffix(catalogListFixture, "}") + `,"downloadUrl":"https://private.invalid/archive"}`,
		"private path":         strings.TrimSuffix(catalogListFixture, "}") + `,"targetPath":"/private/services"}`,
		"row id mismatch":      strings.Replace(catalogListFixture, `"rowId":"different-package"`, `"rowId":"other"`, 1),
		"not approved":         strings.Replace(catalogListFixture, `"approved":true`, `"approved":false`, 1),
		"installed no service": strings.Replace(catalogListFixture, `"installed":false`, `"installed":true`, 1),
	}
	for name, raw := range rowCases {
		t.Run("row "+name, func(t *testing.T) {
			if _, ok := operatorCatalogRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid catalog row was accepted")
			}
		})
	}
	previewCases := map[string]string{
		"wrong scope":     strings.Replace(string(preview), `"scope":"catalog"`, `"scope":"runtime"`, 1),
		"wrong effect":    strings.Replace(string(preview), `"catalog_install"`, `"install_runtime"`, 1),
		"wrong target":    strings.Replace(string(preview), `"targets":["catalog-service"]`, `"targets":["other-service"]`, 1),
		"bad phrase":      strings.Replace(string(preview), strings.Repeat("a", 32), strings.Repeat("z", 32), 1),
		"private archive": strings.TrimSuffix(string(preview), "}") + `,"downloadUrl":"https://private.invalid/archive"}`,
	}
	for name, raw := range previewCases {
		t.Run("preview "+name, func(t *testing.T) {
			var decoded OperatorCatalogPreview
			if decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes) == nil && operatorCatalogPreviewValid(decoded) {
				t.Fatal("invalid catalog preview was accepted")
			}
		})
	}
}

func TestOperatorCatalogReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 2)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		data := OperatorPage[json.RawMessage]{SnapshotID: "catalog-snapshot", SourceRevision: "safe-revision",
			Rows:      []json.RawMessage{json.RawMessage(catalogListFixture), json.RawMessage(catalogInstalledFixture)},
			ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "catalog-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	page, err := client.OperatorCatalog(context.Background(), nil)
	if err != nil || len(page.Rows) != 2 || !page.Rows[1].Installed {
		t.Fatalf("Catalog page failed: %v", err)
	}
	if got, want := <-calls, "GET /api/operator/v2/catalog?limit=25"; got != want {
		t.Fatalf("Catalog request = %s, want %s", got, want)
	}
}

func TestOperatorCatalogAvailabilityAndPreviewValidateBindings(t *testing.T) {
	now := time.Now().UTC()
	availability, _ := json.Marshal(catalogAvailabilityFixture())
	preview, _ := json.Marshal(catalogPreviewFixture())
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var data any
		switch r.URL.Path {
		case "/api/operator/v2/catalog/different-package/install/availability":
			data = json.RawMessage(availability)
		case "/api/operator/v2/catalog/different-package/install/preview":
			body, _ := io.ReadAll(r.Body)
			if r.Method != http.MethodPost || !strings.HasPrefix(string(body), `{"expectedRevision":"`) ||
				!strings.HasSuffix(string(body), `"}`) {
				t.Error("preview request body or method changed")
			}
			data = json.RawMessage(preview)
		default:
			t.Error("unexpected catalog install request " + r.URL.Path)
			http.NotFound(w, r)
			return
		}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[any]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	gotAvailability, err := client.OperatorCatalogAvailability(context.Background(), "different-package")
	if err != nil || gotAvailability.ExpectedRevision != "catalog-revision" || gotAvailability.Selection.SHA256 != strings.Repeat("a", 64) {
		t.Fatalf("availability rejected: %v", err)
	}
	if _, err := client.OperatorCatalogPreview(context.Background(), "different-package", gotAvailability.ExpectedRevision); err != nil {
		t.Fatalf("preview rejected: %v", err)
	}
	if _, err := client.OperatorCatalogPreview(context.Background(), "different-package", "stale-revision"); err == nil {
		t.Fatal("preview accepted a changed revision")
	}
}

func TestOperatorCatalogExecutePostsExactConfirmedBody(t *testing.T) {
	now := time.Now().UTC()
	preview := catalogPreviewFixture()
	soon := preview.ExpiresAt
	operation := OperatorOperation{OperationID: "operation", ActionID: "service_install", ServiceID: "catalog-service",
		Targets: []string{"catalog-service"}, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: now.Format(operatorUTC), UpdatedAt: now.Format(operatorUTC), ExpiresAt: soon}
	posted := 0
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		posted++
		if r.URL.Path != "/api/operator/v2/catalog/different-package/install/execute" || r.Method != http.MethodPost {
			t.Error("catalog execute used an unexpected route")
		}
		body, _ := io.ReadAll(r.Body)
		var got map[string]string
		if err := json.Unmarshal(body, &got); err != nil {
			t.Error(err)
		}
		want := map[string]string{
			"planId": "plan", "expectedRevision": "catalog-revision", "idempotencyKey": strings.Repeat("k", 24),
			"confirmationId": "confirmation", "confirmationResponse": *preview.Confirmation.PhraseKey,
		}
		if !reflect.DeepEqual(want, got) {
			t.Error("catalog execute body changed")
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
	if _, err := client.OperatorCatalogExecute(context.Background(), rejected, preview); err == nil || posted != 0 {
		t.Fatal("catalog execute accepted an incorrect confirmation")
	}
	submission, err := client.OperatorCatalogExecute(context.Background(), request, preview)
	if err != nil || submission.Kind != "accepted" || submission.Operation.ServiceID != "catalog-service" || posted != 1 {
		t.Fatalf("catalog execute failed: %v", err)
	}
	var decoded OperatorOperation
	if raw, _ := json.Marshal(operation); decodeOperator(raw, &decoded, OperatorResponseBytes) != nil || !decoded.Valid() {
		t.Fatal("catalog operation did not satisfy the closed operation contract")
	}
}

func TestOperatorCatalogRecognizesCanonicalCoreErrors(t *testing.T) {
	cases := []struct {
		name   string
		status int
		code   string
		retry  string
	}{
		{"authorization", 403, "permission_denied", "never"},
		{"source unavailable", 503, "source_unavailable", "read_retry"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"` + tc.code + `","messageKey":"operator.error.` + tc.code + `","retryability":"` + tc.retry + `","fieldErrors":[]}}`))
			}))
			defer server.Close()
			client := &Client{baseURL: server.URL, http: server.Client()}
			_, err := client.OperatorCatalog(context.Background(), nil)
			var public *OperatorPublicError
			if !errors.As(err, &public) || public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
