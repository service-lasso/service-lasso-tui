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

const brokerRowFixture = `{"rowId":"service/example/example.alpha","provider":"local-store","namespace":"service/example","ref":"service/example/example.alpha","status":"present","serviceIds":["inventory-consumer"]}`

func TestOperatorSecretsBrokerDecodesClosedMetadata(t *testing.T) {
	if row, ok := operatorSecretsBrokerRow(json.RawMessage(brokerRowFixture)); !ok {
		t.Fatal("valid broker row was rejected")
	} else if row.Ref != "service/example/example.alpha" || row.Namespace != "service/example" ||
		row.Status != "present" || len(row.ServiceIDs) != 1 || row.ServiceIDs[0] != "inventory-consumer" {
		t.Fatal("broker row decoded incorrectly")
	}
}

func TestOperatorSecretsBrokerRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"private value":      strings.TrimSuffix(brokerRowFixture, "}") + `,"value":"PRIVATE_VALUE_SENTINEL"}`,
		"private hash":       strings.TrimSuffix(brokerRowFixture, "}") + `,"metadata":{"refHash":"PRIVATE"}}`,
		"row id mismatch":    strings.Replace(brokerRowFixture, `"rowId":"service/example/example.alpha"`, `"rowId":"other"`, 1),
		"namespace mismatch": strings.Replace(brokerRowFixture, `"namespace":"service/example"`, `"namespace":"service"`, 1),
		"invalid provider":   strings.Replace(brokerRowFixture, `"provider":"local-store"`, `"provider":"local store"`, 1),
		"invalid status":     strings.Replace(brokerRowFixture, `"status":"present"`, `"status":"revealed"`, 1),
		"path traversal":     strings.ReplaceAll(brokerRowFixture, `service/example/example.alpha`, `service/../example`),
		"duplicate consumer": strings.Replace(brokerRowFixture, `["inventory-consumer"]`, `["inventory-consumer","inventory-consumer"]`, 1),
		"unsorted consumers": strings.Replace(brokerRowFixture, `["inventory-consumer"]`, `["z-service","a-service"]`, 1),
		"invalid consumer":   strings.Replace(brokerRowFixture, `["inventory-consumer"]`, `["bad service"]`, 1),
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			if _, ok := operatorSecretsBrokerRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid broker row was accepted")
			}
		})
	}
}

func TestOperatorSecretsBrokerReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 3)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(brokerRowFixture)}
		var next *string
		if r.URL.Query().Get("cursor") == "" {
			cursor := "broker continuation"
			next = &cursor
		} else {
			rows = []json.RawMessage{json.RawMessage(`{"rowId":"service/other/beta","provider":"vault","namespace":"service/other","ref":"service/other/beta","status":"missing","serviceIds":[]}`)}
		}
		data := OperatorPage[json.RawMessage]{SnapshotID: "broker-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: next, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "broker-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorSecretsBroker(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.NextCursor == nil {
		t.Fatalf("first broker page failed: %v", err)
	}
	second, err := client.OperatorSecretsBroker(context.Background(), first.NextCursor)
	if err != nil || len(second.Rows) != 1 || second.Rows[0].Provider != "vault" || second.NextCursor != nil {
		t.Fatalf("continued broker page failed: %v", err)
	}
	for _, want := range []string{
		"GET /api/operator/v2/secrets-broker?limit=25",
		"GET /api/operator/v2/secrets-broker?cursor=broker+continuation&limit=25",
	} {
		if got := <-calls; got != want {
			t.Fatalf("broker request = %s, want %s", got, want)
		}
	}
}

func TestOperatorSecretsBrokerRecognizesCanonicalCoreErrors(t *testing.T) {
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
			_, err := client.OperatorSecretsBroker(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
