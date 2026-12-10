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

const routesRowFixture = `{"kind":"network","rowId":"route-0-0","serviceId":"app","endpointId":"http","label":"Web API","provider":"traefik","configSource":"generated-config","state":"pending","exposure":"public","protocol":"http","port":18445,"intentOnly":true,"runtimeRunning":false,"traefik":{"routerName":"app-http","serviceName":"app-http-svc","tls":"enabled","entryPoints":["websecure"]}}`
const routesUnsupportedFixture = `{"kind":"mount","rowId":"route-0-1","serviceId":"app","endpointId":"volume","label":"Data volume","provider":"unsupported","configSource":"unavailable","state":"unavailable","exposure":"local","protocol":null,"port":null,"intentOnly":false,"runtimeRunning":false,"traefik":null}`

func TestOperatorRoutesDecodesRows(t *testing.T) {
	var row OperatorRoutesRow
	if decodeOperator(json.RawMessage(routesRowFixture), &row, OperatorResponseBytes) != nil || !operatorRoutesRowValid(row) {
		t.Fatal("valid routes row was rejected")
	}
	if row.ServiceID != "app" || row.Provider != "traefik" || !row.IntentOnly || row.Traefik == nil || row.Traefik.TLS != "enabled" || len(row.Traefik.EntryPoints) != 1 || row.Traefik.EntryPoints[0] != "websecure" || row.State != "pending" {
		t.Fatal("routes row decoded incorrectly")
	}
	var unsupported OperatorRoutesRow
	if decodeOperator(json.RawMessage(routesUnsupportedFixture), &unsupported, OperatorResponseBytes) != nil || !operatorRoutesRowValid(unsupported) {
		t.Fatal("valid unsupported routes row was rejected")
	}
	if unsupported.Provider != "unsupported" || unsupported.Traefik != nil {
		t.Fatal("unsupported routes row decoded incorrectly")
	}
}

func TestOperatorRoutesRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"wrong kind":           strings.Replace(routesRowFixture, `"kind":"network"`, `"kind":"wrong"`, 1),
		"invalid provider":     strings.Replace(routesRowFixture, `"provider":"traefik"`, `"provider":"nginx"`, 1),
		"invalid tls":          strings.Replace(routesRowFixture, `"tls":"enabled"`, `"tls":"auto"`, 1),
		"empty endpoint id":    strings.Replace(routesRowFixture, `"endpointId":"http"`, `"endpointId":""`, 1),
		"private host":         strings.TrimSuffix(routesRowFixture, "}") + `,"host":"private.example.com"}`,
		"private entry points": strings.Replace(routesRowFixture, `"websecure"`, `"/private/entry"`, 1),
		"private rule":         strings.TrimSuffix(routesRowFixture, "}") + "," + `"rule":"Host(private.example.com)"}`,
		"private path":         strings.TrimSuffix(routesRowFixture, "}") + `,"path":"/private/api"}`,
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			var row OperatorRoutesRow
			if decodeOperator(json.RawMessage(raw), &row, OperatorResponseBytes) == nil && operatorRoutesRowValid(row) {
				t.Fatal("invalid Routes row was accepted")
			}
		})
	}
}

func TestOperatorRoutesReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 2)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(routesRowFixture)}
		data := OperatorPage[json.RawMessage]{SnapshotID: "routes-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: nil, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "routes-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorRoutes(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].Provider != "traefik" {
		t.Fatalf("Routes page failed: %v", err)
	}
	for _, want := range []string{"GET /api/operator/v2/routes?limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("Routes request = %s, want %s", got, want)
		}
	}
}

func TestOperatorRoutesRecognizesCanonicalCoreErrors(t *testing.T) {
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
			_, err := client.OperatorRoutes(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
