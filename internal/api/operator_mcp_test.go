package api

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"
	"time"
)

const mcpStatusFixture = `{"kind":"status","rowId":"mcp-status","mode":"read-only","enabled":true,"guardedToolsAvailable":false,"durableOperationsAvailable":false}`
const mcpToolFixture = `{"kind":"tool","rowId":"mcp-tool-0","name":"service_lasso_list_services"}`
const mcpTemplateFixture = `{"kind":"resource_template","rowId":"mcp-resource_template-2","name":"Resource v2.1"}`
const mcpResourceFixture = `{"kind":"resource","rowId":"mcp-resource-1","name":"Service inventory"}`

func TestOperatorMcpDecodesClosedRowKinds(t *testing.T) {
	cases := []struct {
		raw  string
		want OperatorMcpRow
	}{
		{mcpStatusFixture, OperatorMcpRow{RowID: "mcp-status", Status: &OperatorMcpStatus{
			Kind: "status", RowID: "mcp-status", Mode: "read-only", Enabled: true, GuardedToolsAvailable: false, DurableOperationsAvailable: false}}},
		{mcpToolFixture, OperatorMcpRow{RowID: "mcp-tool-0", Tool: &OperatorMcpTool{
			Kind: "tool", RowID: "mcp-tool-0", Name: "service_lasso_list_services"}}},
		{mcpResourceFixture, OperatorMcpRow{RowID: "mcp-resource-1", Resource: &OperatorMcpResource{
			Kind: "resource", RowID: "mcp-resource-1", Name: "Service inventory"}}},
		{mcpTemplateFixture, OperatorMcpRow{RowID: "mcp-resource_template-2", Resource: &OperatorMcpResource{
			Kind: "resource_template", RowID: "mcp-resource_template-2", Name: "Resource v2.1"}}},
	}
	for _, tc := range cases {
		t.Run(tc.want.RowID, func(t *testing.T) {
			if got, ok := operatorMcpRow(json.RawMessage(tc.raw)); !ok || !reflect.DeepEqual(got, tc.want) {
				t.Fatalf("closed row did not decode: %+v", got)
			}
		})
	}
}

func TestOperatorMcpRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"wrong status row id": strings.Replace(mcpStatusFixture, "mcp-status", "wrong-status", 1),
		"invalid mode":        strings.Replace(mcpStatusFixture, "read-only", "invalid-mode", 1),
		"private schema":      strings.TrimSuffix(mcpToolFixture, "}") + `,"schema":{"private":"sentinel"}}`,
		"private description": strings.TrimSuffix(mcpResourceFixture, "}") + `,"description":"private-sentinel"}`,
		"private uri":         strings.TrimSuffix(mcpResourceFixture, "}") + `,"uri":"private://sentinel"}`,
		"empty tool name":     strings.Replace(mcpToolFixture, `"service_lasso_list_services"`, `""`, 1),
		"oversized name":      strings.Replace(mcpToolFixture, "service_lasso_list_services", strings.Repeat("a", 200), 1),
		"unknown kind":        strings.Replace(mcpStatusFixture, `"kind":"status"`, `"kind":"unknown"`, 1),
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			if _, ok := operatorMcpRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid MCP row was accepted")
			}
		})
	}
}

func TestOperatorMcpReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 3)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(mcpStatusFixture)}
		var next *string
		switch r.URL.Query().Get("cursor") {
		case "":
			cursor := "bound continuation"
			next = &cursor
		case "bound continuation":
			rows = []json.RawMessage{json.RawMessage(mcpToolFixture)}
		case "invalid":
			rows = []json.RawMessage{json.RawMessage(mcpToolFixture), json.RawMessage(`{"kind":"tool","private":"sentinel"}`)}
		}
		data := OperatorPage[json.RawMessage]{SnapshotID: "mcp-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: next, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "mcp-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorMcp(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].Status == nil || first.NextCursor == nil {
		t.Fatalf("initial MCP page failed: %v", err)
	}
	second, err := client.OperatorMcp(context.Background(), first.NextCursor)
	if err != nil || len(second.Rows) != 1 || second.Rows[0].Tool == nil || second.NextCursor != nil || second.SnapshotID != first.SnapshotID {
		t.Fatalf("continued MCP page failed: %v", err)
	}
	bad := "invalid"
	partial, err := client.OperatorMcp(context.Background(), &bad)
	var responseErr *OperatorError
	if !errors.As(err, &responseErr) || responseErr.Stage != "response" || partial.Rows != nil || strings.Contains(err.Error(), "sentinel") {
		t.Fatal("malformed page exposed partial rows or raw data")
	}
	for _, want := range []string{"GET /api/operator/v2/mcp?limit=25", "GET /api/operator/v2/mcp?cursor=bound+continuation&limit=25", "GET /api/operator/v2/mcp?cursor=invalid&limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("MCP request = %s, want %s", got, want)
		}
	}
}

func TestOperatorMcpRecognizesCanonicalCoreErrors(t *testing.T) {
	cases := []struct {
		name   string
		field  string
		status int
		code   string
		retry  string
		typed  bool
	}{
		{"authorization", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 403, "permission_denied", "never", true},
		{"authentication", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 401, "authentication_required", "never", true},
		{"source unavailable", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 503, "source_unavailable", "read_retry", true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request"` + tc.field +
					`,"error":{"code":"` + tc.code + `","messageKey":"operator.error.` + tc.code +
					`","retryability":"` + tc.retry + `","fieldErrors":[]}}`))
			}))
			defer server.Close()
			client := &Client{baseURL: server.URL, http: server.Client()}
			_, err := client.OperatorMcp(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
