package api

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"
	"time"
)

func trustTestClient(t *testing.T, handler http.Handler) (*Client, *httptest.Server) {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	client, err := NewClient(server.URL, server.Client(), "trust-token")
	if err != nil {
		t.Fatal(err)
	}
	return client, server
}

func TestGetTrustCertificatesParsesFlexibleShapesAndFallback(t *testing.T) {
	const fingerprint = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
	now := time.Date(2026, 1, 1, 0, 0, 0, 0, time.UTC)
	paths := []string{}
	client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.Header.Get("x-service-lasso-admin-token") != "trust-token" {
			t.Errorf("unexpected trust request %s %s", r.Method, r.URL.Path)
		}
		paths = append(paths, r.URL.Path)
		switch r.URL.Path {
		case "/api/v1/trust/certificates":
			body := map[string]any{"certificates": []any{
				map[string]any{
					"id": "pub-1", "displayName": "Example Publisher", "publisherId": "pub-1",
					"kind": "publisher", "sha256": fingerprint, "notBefore": "2025-01-01T00:00:00Z",
					"notAfter": now.Add(82 * 24 * time.Hour).Format(time.RFC3339), "status": "active",
					"scope": []string{"repo-a", "repo-b"}, "approvalMethod": "operator",
				},
				map[string]any{
					"certId": "ca-1", "subject": "Example Root CA", "kind": "root_ca",
					"fingerprintSha256": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
					"valid_from":        "2024-01-01T00:00:00Z", "expires_at": now.Add(12 * 24 * time.Hour).Format(time.RFC3339),
					"status": "active", "repos": "service/demo", "approvedBy": "bootstrap",
				},
				map[string]any{
					"keyId": "leaf-1", "name": "Example TLS Leaf", "kind": "tls_leaf",
					"fingerprint": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
					"not_after":   now.Add(-3 * 24 * time.Hour).Format(time.RFC3339), "status": "active",
					"sans": []string{"localhost"},
				},
			}}
			_ = json.NewEncoder(w).Encode(body)
		default:
			t.Errorf("unexpected fallback path %s", r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	result, err := client.GetTrustCertificates(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	if !result.Available || len(result.Certificates) != 3 {
		t.Fatalf("unexpected certificates result: %+v", result)
	}
	if !reflect.DeepEqual(paths, []string{"/api/v1/trust/certificates"}) {
		t.Fatalf("unexpected trust paths: %v", paths)
	}
	publisher := result.Certificates[0]
	if publisher.ID != "pub-1" || publisher.Name != "Example Publisher" || publisher.PublisherID != "pub-1" ||
		publisher.Kind != "Publisher" || publisher.Fingerprint != fingerprint || publisher.ShortFingerprint() != fingerprint[:12] ||
		publisher.Status != "active" || publisher.ApprovalMethod != "operator" ||
		!reflect.DeepEqual(publisher.Scope, []string{"repo-a", "repo-b"}) {
		t.Fatalf("publisher certificate parsed incorrectly: %+v", publisher)
	}
	ca := result.Certificates[1]
	if ca.ID != "ca-1" || ca.Name != "Example Root CA" || ca.Kind != "TLS CA" ||
		!reflect.DeepEqual(ca.Scope, []string{"service/demo"}) || ca.ApprovalMethod != "bootstrap" {
		t.Fatalf("TLS CA parsed incorrectly: %+v", ca)
	}
	leaf := result.Certificates[2]
	if leaf.ID != "leaf-1" || leaf.Kind != "TLS Leaf" || !reflect.DeepEqual(leaf.Scope, []string{"localhost"}) {
		t.Fatalf("TLS leaf parsed incorrectly: %+v", leaf)
	}
}

func TestGetTrustCertificatesFallsBackAndTreatsMissingAsUnavailable(t *testing.T) {
	paths := []string{}
	client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		paths = append(paths, r.URL.Path)
		switch r.URL.Path {
		case "/api/v1/trust/certificates":
			w.WriteHeader(http.StatusNotFound)
		case "/api/v1/certificates":
			_ = json.NewEncoder(w).Encode([]any{map[string]any{"id": "legacy", "name": "Legacy Cert", "kind": "ca", "fingerprint": "1234567890abcdef"}})
		default:
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	result, err := client.GetTrustCertificates(context.Background())
	if err != nil || !result.Available || len(result.Certificates) != 1 ||
		result.Certificates[0].Name != "Legacy Cert" || result.Certificates[0].Kind != "TLS CA" {
		t.Fatalf("legacy certificate fallback failed: %+v %v", result, err)
	}
	if !reflect.DeepEqual(paths, []string{"/api/v1/trust/certificates", "/api/v1/certificates"}) {
		t.Fatalf("fallback paths = %v", paths)
	}

	for _, status := range []int{http.StatusNotFound, http.StatusMethodNotAllowed} {
		client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			w.WriteHeader(status)
		}))
		result, err := client.GetTrustCertificates(context.Background())
		if err != nil || result.Available || result.Certificates != nil {
			t.Fatalf("status %d was not treated as unavailable: %+v %v", status, result, err)
		}
	}

	client, _ = trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/api/v1/trust/certificates" {
			w.WriteHeader(http.StatusNotFound)
			return
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"items": []any{map[string]any{"id": "item", "name": "Item Cert", "kind": "publisher"}}})
	}))
	result, err = client.GetTrustCertificates(context.Background())
	if err != nil || !result.Available || len(result.Certificates) != 1 || result.Certificates[0].Name != "Item Cert" {
		t.Fatalf("items wrapper fallback failed: %+v %v", result, err)
	}
}

func TestEvaluateCertificateExpiryAndEffectiveStatus(t *testing.T) {
	now := time.Date(2026, 1, 1, 12, 0, 0, 0, time.UTC)
	cases := []struct {
		name  string
		value string
		want  CertificateExpiry
	}{
		{"valid", now.Add(82 * 24 * time.Hour).Format(time.RFC3339), CertificateExpiry{"valid", 82, "Valid (82d)"}},
		{"expiring", now.Add(12 * 24 * time.Hour).Format(time.RFC3339Nano), CertificateExpiry{"expiring_soon", 12, "Expiring (12d)"}},
		{"expired days", now.Add(-3 * 24 * time.Hour).Format(time.RFC3339), CertificateExpiry{"expired", -3, "Expired (-3d)"}},
		{"expired hours", now.Add(-4 * time.Hour).Format(time.RFC3339), CertificateExpiry{"expired", 0, "Expired (0d)"}},
		{"boundary now", now.Format(time.RFC3339), CertificateExpiry{"expired", 0, "Expired (0d)"}},
		{"empty", "", CertificateExpiry{"unknown", 0, "Unknown"}},
		{"invalid", "not-a-timestamp", CertificateExpiry{"unknown", 0, "Unknown"}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if got := EvaluateCertificateExpiry(tc.value, now); got != tc.want {
				t.Fatalf("expiry = %+v, want %+v", got, tc.want)
			}
		})
	}

	validExpiry := now.Add(40 * 24 * time.Hour).Format(time.RFC3339)
	expiredExpiry := now.Add(-time.Hour).Format(time.RFC3339)
	statusCases := []struct {
		name string
		cert TrustCertificate
		want string
	}{
		{"active valid", TrustCertificate{Status: "active", ExpiresAt: validExpiry}, "Active"},
		{"active expired", TrustCertificate{Status: "active", ExpiresAt: expiredExpiry}, "Expired"},
		{"active unknown expiry", TrustCertificate{Status: "active"}, "Unknown"},
		{"raw expired", TrustCertificate{Status: "expired", ExpiresAt: validExpiry}, "Expired"},
		{"revoked", TrustCertificate{Status: "revoked", ExpiresAt: validExpiry}, "Revoked"},
		{"disabled", TrustCertificate{Status: "disabled", ExpiresAt: validExpiry}, "Disabled"},
		{"empty status", TrustCertificate{ExpiresAt: validExpiry}, "Unknown"},
	}
	for _, tc := range statusCases {
		t.Run(tc.name, func(t *testing.T) {
			if got := EffectiveTrustStatus(tc.cert, now); got != tc.want {
				t.Fatalf("effective status = %q, want %q", got, tc.want)
			}
		})
	}
}

func TestGetTrustServicesParsesRowsAndNormalizesApproval(t *testing.T) {
	client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodGet || r.URL.Path != "/api/v1/trust/services" || r.Header.Get("x-service-lasso-admin-token") != "trust-token" {
			t.Errorf("unexpected trust services request: %s %s", r.Method, r.URL.Path)
		}
		_ = json.NewEncoder(w).Encode(map[string]any{"rows": []any{
			map[string]any{
				"service_id": "demo-api", "approval_status": "awaiting-approval",
				"publisherId": "pub-1", "publisherName": "Example Publisher",
				"fingerprint": "abcd", "expires_at": "2027-01-01T00:00:00Z",
				"allow_insecure_execution": true, "reason": "new publisher",
			},
			map[string]any{
				"id": "demo-web", "approvalStatus": "insecure_override",
				"allowInsecureUpdates": true,
			},
		}})
	}))
	result, err := client.GetTrustServices(context.Background())
	if err != nil || !result.Available || len(result.Services) != 2 {
		t.Fatalf("unexpected services result: %+v %v", result, err)
	}
	apiStatus := result.Services["demo-api"]
	if apiStatus.ApprovalStatus != "awaiting_approval" || apiStatus.PublisherID != "pub-1" ||
		apiStatus.PublisherName != "Example Publisher" || !apiStatus.AllowInsecureExecution ||
		apiStatus.Reason != "new publisher" || apiStatus.CertExpiresAt != "2027-01-01T00:00:00Z" {
		t.Fatalf("service trust row parsed incorrectly: %+v", apiStatus)
	}
	if result.Services["demo-web"].ApprovalStatus != "insecure_override" || !result.Services["demo-web"].AllowInsecureUpdates {
		t.Fatalf("second service trust row parsed incorrectly: %+v", result.Services["demo-web"])
	}

	for _, status := range []int{http.StatusNotFound, http.StatusMethodNotAllowed} {
		client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			w.WriteHeader(status)
		}))
		result, err := client.GetTrustServices(context.Background())
		if err != nil || result.Available || len(result.Services) != 0 {
			t.Fatalf("status %d was not unavailable: %+v %v", status, result, err)
		}
	}
}

func TestApproveTrustServiceRequiresConfirmedValidResponse(t *testing.T) {
	var method, path string
	var body map[string]any
	replyBody := `{"serviceId":"demo-api","approvalStatus":"approved","publisherId":"pub-1"}`
	statusCode := http.StatusOK
	client, _ := trustTestClient(t, http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		method, path = r.Method, r.URL.Path
		if r.Header.Get("x-service-lasso-admin-token") != "trust-token" || r.Header.Get("Content-Type") != "application/json" {
			t.Errorf("unexpected trust approve headers")
		}
		body = map[string]any{}
		if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
			t.Errorf("invalid approve request body: %v", err)
		}
		w.WriteHeader(statusCode)
		_, _ = w.Write([]byte(replyBody))
	}))
	result, err := client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1", Fingerprint: "fp-1"})
	if err != nil || result.ApprovalStatus != "approved" || result.ServiceID != "demo-api" || result.PublisherID != "pub-1" {
		t.Fatalf("approve failed: %+v %v", result, err)
	}
	if method != http.MethodPost || path != "/api/v1/trust/services/demo-api/approve" {
		t.Fatalf("unexpected approve request %s %s", method, path)
	}
	if !reflect.DeepEqual(body, map[string]any{"publisherId": "pub-1", "fingerprint": "fp-1"}) {
		t.Fatalf("unexpected approve body %v", body)
	}

	_, err = client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1"})
	if err != nil || body["fingerprint"] != nil || body["publisherId"] != "pub-1" {
		t.Fatalf("fingerprint was not omitted when empty: %v %v", body, err)
	}

	replyBody = `{"status":"ok"}`
	result, err = client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1"})
	if err != nil || result.ApprovalStatus != "approved" {
		t.Fatalf("explicit ok response not normalized: %+v %v", result, err)
	}

	replyBody = `{}`
	result, err = client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1"})
	if err != nil || result.ApprovalStatus != "" {
		t.Fatalf("empty confirmation was defaulted to approved: %+v %v", result, err)
	}

	replyBody = `{not-json`
	if _, err := client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1"}); err == nil {
		t.Fatal("malformed approve response was accepted")
	}

	statusCode = http.StatusInternalServerError
	replyBody = `{"approvalStatus":"approved"}`
	if _, err := client.ApproveTrustService(context.Background(), "demo-api", ApproveTrustServiceRequest{PublisherID: "pub-1"}); err == nil {
		t.Fatal("failed approve HTTP status was accepted")
	} else if strings.Contains(err.Error(), "approved") {
		t.Fatalf("approve error leaked response payload: %v", err)
	}
}
