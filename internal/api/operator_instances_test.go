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

const instanceRowFixture = `{"id":"sl_0123456789abcdef","name":"Service Lasso (sl_0123456789abcdef)","baseUrl":"http://127.0.0.1:17883","status":"active","lastSeen":"2026-12-07T00:00:00.000Z"}`
const instanceNullFixture = `{"id":"sl_fedcba9876543210","name":"Service Lasso (sl_fedcba9876543210)","baseUrl":null,"status":"stale","lastSeen":null}`

func TestOperatorInstancesDecodesClosedRows(t *testing.T) {
	row, ok := operatorInstanceRow(json.RawMessage(instanceRowFixture))
	if !ok || row.BaseURL == nil || *row.BaseURL != "http://127.0.0.1:17883" || row.Status != "active" {
		t.Fatal("valid instance row was rejected")
	}
	nullRow, ok := operatorInstanceRow(json.RawMessage(instanceNullFixture))
	if !ok || nullRow.BaseURL != nil || nullRow.LastSeen != nil || nullRow.Status != "stale" {
		t.Fatal("valid null-baseUrl instance row was rejected")
	}
}

func TestOperatorInstancesRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"private roots":     strings.TrimSuffix(instanceRowFixture, "}") + `,"workspaceRoot":"/private/workspace"}`,
		"private token":     strings.TrimSuffix(instanceRowFixture, "}") + `,"token":"PRIVATE_TOKEN"}`,
		"invalid id":        strings.Replace(instanceRowFixture, `sl_0123456789abcdef`, `sl_nothex`, 1),
		"invalid status":    strings.Replace(instanceRowFixture, `"status":"active"`, `"status":"running"`, 1),
		"remote base url":   strings.Replace(instanceRowFixture, `http://127.0.0.1:17883`, `http://192.0.2.4:17883`, 1),
		"userinfo base url": strings.Replace(instanceRowFixture, `http://127.0.0.1:17883`, `http://user:pass@127.0.0.1:17883`, 1),
		"path base url":     strings.Replace(instanceRowFixture, `http://127.0.0.1:17883`, `http://127.0.0.1:17883/private`, 1),
		"noncanonical time": strings.Replace(instanceRowFixture, `2026-12-07T00:00:00.000Z`, `2026-12-07T00:00:00Z`, 1),
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			if _, ok := operatorInstanceRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid instance row was accepted")
			}
		})
	}
}

func TestOperatorInstancesReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 2)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(instanceRowFixture), json.RawMessage(instanceNullFixture)}
		data := OperatorPage[json.RawMessage]{SnapshotID: "instances-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: nil, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "instances-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	page, err := client.OperatorInstances(context.Background(), nil)
	if err != nil || len(page.Rows) != 2 || page.Rows[1].BaseURL != nil {
		t.Fatalf("Instances page failed: %v", err)
	}
	if got, want := <-calls, "GET /api/operator/v2/instances?limit=25"; got != want {
		t.Fatalf("Instances request = %s, want %s", got, want)
	}
}

func TestOperatorInstancesRecognizesCanonicalCoreErrors(t *testing.T) {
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
			_, err := client.OperatorInstances(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
