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

const networkEndpointFixture = `{"kind":"network","rowId":"network-0-0","serviceId":"app","endpointId":"http","label":"Web API","protocol":"http","port":18445,"exposure":"public","allocated":true,"source":"manifest.endpoints","availability":{"supported":true,"available":true,"reasonCode":null}}`
const networkEndpointNoPortFixture = `{"kind":"url","rowId":"network-0-1","serviceId":"app","endpointId":"~1","label":"Remote","protocol":null,"port":null,"exposure":"lan","allocated":false,"source":"manifest.urls","availability":{"supported":true,"available":false,"reasonCode":"dependency_blocked"}}`

func TestOperatorNetworkDecodesEndpointRows(t *testing.T) {
	var row OperatorNetworkRow
	if decodeOperator(json.RawMessage(networkEndpointFixture), &row, OperatorResponseBytes) != nil || !operatorNetworkRowValid(row) {
		t.Fatal("valid endpoint row was rejected")
	}
	if row.ServiceID != "app" || row.EndpointID != "http" || row.Label != "Web API" || *row.Protocol != "http" || *row.Port != 18445 || row.Exposure != "public" || !row.Allocated {
		t.Fatal("endpoint row decoded incorrectly")
	}
	var noPort OperatorNetworkRow
	if decodeOperator(json.RawMessage(networkEndpointNoPortFixture), &noPort, OperatorResponseBytes) != nil || !operatorNetworkRowValid(noPort) {
		t.Fatal("valid unallocated endpoint row was rejected")
	}
	if noPort.Port != nil || noPort.Protocol != nil || noPort.Allocated || noPort.Exposure != "lan" || noPort.EndpointID != "~1" {
		t.Fatal("unallocated endpoint row decoded incorrectly")
	}
}

func TestOperatorNetworkRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"wrong kind":        strings.Replace(networkEndpointFixture, `"kind":"network"`, `"kind":"wrong"`, 1),
		"invalid protocol":  strings.Replace(networkEndpointFixture, `"protocol":"http"`, `"protocol":"ftp"`, 1),
		"invalid exposure":  strings.Replace(networkEndpointFixture, `"exposure":"public"`, `"exposure":"internal"`, 1),
		"invalid port":      strings.Replace(networkEndpointFixture, `"port":18445`, `"port":99999`, 1),
		"negative port":     strings.Replace(networkEndpointFixture, `"port":18445`, `"port":-1`, 1),
		"empty endpoint id": strings.Replace(networkEndpointFixture, `"endpointId":"http"`, `"endpointId":""`, 1),
		"wrong allocation":  strings.Replace(networkEndpointFixture, `"allocated":true`, `"allocated":false`, 1),
		"private bind":      strings.TrimSuffix(networkEndpointFixture, "}") + `,"bind":"127.0.0.1"}`,
		"private url":       strings.TrimSuffix(networkEndpointFixture, "}") + `,"url":"https://private.invalid"}`,
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			var row OperatorNetworkRow
			if decodeOperator(json.RawMessage(raw), &row, OperatorResponseBytes) == nil && operatorNetworkRowValid(row) {
				t.Fatal("invalid Network row was accepted")
			}
		})
	}
}

func TestOperatorNetworkReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 2)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(networkEndpointFixture)}
		var next *string
		if r.URL.Query().Get("cursor") == "" {
			cursor := "continuation"
			next = &cursor
		}
		data := OperatorPage[json.RawMessage]{SnapshotID: "network-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: next, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "network-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorNetwork(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].ServiceID != "app" || first.NextCursor == nil {
		t.Fatalf("initial Network page failed: %v", err)
	}
	for _, want := range []string{"GET /api/operator/v2/network?limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("Network request = %s, want %s", got, want)
		}
	}
}

func TestOperatorNetworkRecognizesCanonicalCoreErrors(t *testing.T) {
	cases := []struct {
		name   string
		status int
		code   string
		retry  string
		typed  bool
	}{
		{"authorization", 403, "permission_denied", "never", true},
		{"authentication", 401, "authentication_required", "never", true},
		{"source unavailable", 503, "source_unavailable", "read_retry", true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"` + tc.code + `","messageKey":"operator.error.` + tc.code + `","retryability":"` + tc.retry + `","fieldErrors":[]}}`))
			}))
			defer server.Close()
			client := &Client{baseURL: server.URL, http: server.Client()}
			_, err := client.OperatorNetwork(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
