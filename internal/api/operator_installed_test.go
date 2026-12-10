package api

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

const installedRowFixture = `{"kind":"installed","rowId":"installed-app-0","serviceId":"app","displayName":"Application","role":"service","declaredVersion":"1.2.3","installed":true,"configured":true,"running":true,"installedVersion":"2026.12.7-abcdef0"}`
const installedNotInstalledFixture = `{"kind":"installed","rowId":"installed-provider-0","serviceId":"provider","displayName":"Provider","role":"provider","declaredVersion":"2.0.0","installed":false,"configured":false,"running":false,"installedVersion":null}`

func TestOperatorInstalledDecodesRows(t *testing.T) {
	var row OperatorInstalledRow
	if decodeOperator(json.RawMessage(installedRowFixture), &row, OperatorResponseBytes) != nil || !operatorInstalledRowValid(row) {
		t.Fatal("valid installed row was rejected")
	}
	if row.ServiceID != "app" || row.Role != "service" || !row.Installed || !row.Running || *row.InstalledVersion != "2026.12.7-abcdef0" {
		t.Fatal("installed row decoded incorrectly")
	}
	var notInstalled OperatorInstalledRow
	if decodeOperator(json.RawMessage(installedNotInstalledFixture), &notInstalled, OperatorResponseBytes) != nil || !operatorInstalledRowValid(notInstalled) {
		t.Fatal("valid not-installed row was rejected")
	}
	if notInstalled.Installed || notInstalled.InstalledVersion != nil {
		t.Fatal("not-installed row decoded incorrectly")
	}
}

func TestOperatorInstalledRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"wrong kind":        strings.Replace(installedRowFixture, `"kind":"installed"`, `"kind":"wrong"`, 1),
		"invalid role":      strings.Replace(installedRowFixture, `"role":"service"`, `"role":"unknown"`, 1),
		"empty service id":  strings.Replace(installedRowFixture, `"serviceId":"app"`, `"serviceId":""`, 1),
		"invalid version":   strings.Replace(installedRowFixture, `"declaredVersion":"1.2.3"`, `"declaredVersion":"../private"`, 1),
		"private path":      strings.TrimSuffix(installedRowFixture, "}") + `,"manifestPath":"/private/service.json"}`,
		"private artifacts": strings.TrimSuffix(installedRowFixture, "}") + `,"extractedPath":"/private/artifacts"}`,
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			var row OperatorInstalledRow
			if decodeOperator(json.RawMessage(raw), &row, OperatorResponseBytes) == nil && operatorInstalledRowValid(row) {
				t.Fatal("invalid Installed row was accepted")
			}
		})
	}
}

func TestOperatorInstalledReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 2)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(installedRowFixture)}
		data := OperatorPage[json.RawMessage]{SnapshotID: "installed-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: nil, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "installed-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorInstalled(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].ServiceID != "app" {
		t.Fatalf("Installed page failed: %v", err)
	}
	for _, want := range []string{"GET /api/operator/v2/installed?limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("Installed request = %s, want %s", got, want)
		}
	}
}

func TestOperatorInstalledRecognizesCanonicalCoreErrors(t *testing.T) {
	cases := []struct {
		name   string
		status int
		code   string
		retry  string
		typed  bool
	}{
		{"authorization", 403, "permission_denied", "never", true},
		{"authentication", 401, "authentication_required", "never", true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"` + tc.code + `","messageKey":"operator.error.` + tc.code + `","retryability":"` + tc.retry + `","fieldErrors":[]}}`))
			}))
			defer server.Close()
			client := &Client{baseURL: server.URL, http: server.Client()}
			_, err := client.OperatorInstalled(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
