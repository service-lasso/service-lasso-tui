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

const telemetryObservedAt = "2026-12-07T00:00:00.000Z"
const telemetryExporterFixture = `{"kind":"exporter","rowId":"telemetry-exporter","scope":"runtime","observedAt":"` + telemetryObservedAt + `","status":"configured","endpointConfigured":true,"exportMode":"dry_run","continuousStatus":"running","headersConfigured":true,"intervalMs":60000,"inFlight":false,"lastAttemptAt":"` + telemetryObservedAt + `","lastStatus":"sent","exporterStatusCode":204}`
const telemetrySummaryFixture = `{"kind":"api_summary","rowId":"telemetry-api-summary","scope":"runtime","observedAt":"` + telemetryObservedAt + `","capacity":256,"retainedCount":10,"droppedCount":2,"totalObservedCount":12,"mutatingCount":3,"serviceCount":1,"signalCount":4}`
const telemetryStatusFixture = `{"kind":"api_status","rowId":"api_status-2xx","scope":"runtime","observedAt":"` + telemetryObservedAt + `","bucket":"2xx","count":8}`
const telemetryLatencyFixture = `{"kind":"api_latency","rowId":"api_latency-lt_50ms","scope":"runtime","observedAt":"` + telemetryObservedAt + `","bucket":"lt_50ms","count":5}`

func TestOperatorTelemetryDecodesClosedRowKinds(t *testing.T) {
	interval, code := 60000, 204
	attempt, lastStatus := telemetryObservedAt, "sent"
	cases := []struct {
		raw  string
		want OperatorTelemetryRow
	}{
		{telemetryExporterFixture, OperatorTelemetryRow{RowID: "telemetry-exporter", Exporter: &OperatorTelemetryExporter{
			Kind: "exporter", RowID: "telemetry-exporter", Scope: "runtime", ObservedAt: telemetryObservedAt,
			Status: "configured", EndpointConfigured: true, ExportMode: "dry_run", ContinuousStatus: "running",
			HeadersConfigured: true, IntervalMs: &interval, InFlight: false, LastAttemptAt: &attempt,
			LastStatus: &lastStatus, ExporterStatusCode: &code}}},
		{telemetrySummaryFixture, OperatorTelemetryRow{RowID: "telemetry-api-summary", Summary: &OperatorTelemetrySummary{
			Kind: "api_summary", RowID: "telemetry-api-summary", Scope: "runtime", ObservedAt: telemetryObservedAt,
			Capacity: 256, RetainedCount: 10, DroppedCount: 2, TotalObservedCount: 12, MutatingCount: 3, ServiceCount: 1, SignalCount: 4}}},
		{telemetryStatusFixture, OperatorTelemetryRow{RowID: "api_status-2xx", Status: &OperatorTelemetryStatus{
			Kind: "api_status", RowID: "api_status-2xx", Scope: "runtime", ObservedAt: telemetryObservedAt, Bucket: "2xx", Count: 8}}},
		{telemetryLatencyFixture, OperatorTelemetryRow{RowID: "api_latency-lt_50ms", Latency: &OperatorTelemetryLatency{
			Kind: "api_latency", RowID: "api_latency-lt_50ms", Scope: "runtime", ObservedAt: telemetryObservedAt, Bucket: "lt_50ms", Count: 5}}},
	}
	for _, tc := range cases {
		t.Run(tc.want.RowID, func(t *testing.T) {
			if got, ok := operatorTelemetryRow(json.RawMessage(tc.raw)); !ok || !reflect.DeepEqual(got, tc.want) {
				t.Fatalf("closed row did not decode: %+v", got)
			}
		})
	}
}

func TestOperatorTelemetryRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"unknown kind":           strings.Replace(telemetrySummaryFixture, `"kind":"api_summary"`, `"kind":"unknown"`, 1),
		"wrong exporter row id":  strings.Replace(telemetryExporterFixture, "telemetry-exporter", "wrong-exporter", 1),
		"wrong summary row id":   strings.Replace(telemetrySummaryFixture, "telemetry-api-summary", "wrong-summary", 1),
		"wrong scope":            strings.Replace(telemetrySummaryFixture, `"scope":"runtime"`, `"scope":"service"`, 1),
		"noncanonical observed":  strings.Replace(telemetrySummaryFixture, telemetryObservedAt, "2026-12-07T00:00:00Z", 1),
		"invalid exporter state": strings.Replace(telemetryExporterFixture, `"status":"configured"`, `"status":"unknown"`, 1),
		"invalid export mode":    strings.Replace(telemetryExporterFixture, `"dry_run"`, "maybe", 1),
		"invalid continuous":     strings.Replace(telemetryExporterFixture, `"running"`, "stalled", 1),
		"zero interval":          strings.Replace(telemetryExporterFixture, `"intervalMs":60000`, `"intervalMs":0`, 1),
		"negative interval":      strings.Replace(telemetryExporterFixture, `"intervalMs":60000`, `"intervalMs":-1`, 1),
		"invalid last status":    strings.Replace(telemetryExporterFixture, `"lastStatus":"sent"`, `"lastStatus":"unknown"`, 1),
		"invalid http status":    strings.Replace(telemetryExporterFixture, `"exporterStatusCode":204`, `"exporterStatusCode":999`, 1),
		"retained over capacity": strings.Replace(telemetrySummaryFixture, `"retainedCount":10`, `"retainedCount":300`, 1),
		"bad total":              strings.Replace(telemetrySummaryFixture, `"totalObservedCount":12`, `"totalObservedCount":13`, 1),
		"mutating over retained": strings.Replace(telemetrySummaryFixture, `"mutatingCount":3`, `"mutatingCount":11`, 1),
		"negative capacity":      strings.Replace(telemetrySummaryFixture, `"capacity":256`, `"capacity":-1`, 1),
		"invalid status bucket":  strings.Replace(telemetryStatusFixture, `"bucket":"2xx"`, `"bucket":"6xx"`, 1),
		"mismatched status id":   strings.Replace(telemetryStatusFixture, "api_status-2xx", "api_status-1xx", 1),
		"negative status count":  strings.Replace(telemetryStatusFixture, `"count":8`, `"count":-1`, 1),
		"invalid latency bucket": strings.Replace(telemetryLatencyFixture, `"bucket":"lt_50ms"`, `"bucket":"1ms"`, 1),
		"mismatched latency id":  strings.Replace(telemetryLatencyFixture, "api_latency-lt_50ms", "api_latency-1s_plus", 1),
		"private endpoint":       strings.TrimSuffix(telemetryExporterFixture, "}") + `,"endpoint":"https://private.invalid"}`,
		"private headers":        strings.TrimSuffix(telemetryExporterFixture, "}") + `,"headers":{"authorization":"private-sentinel"}}`,
		"private route":          strings.TrimSuffix(telemetrySummaryFixture, "}") + `,"routeTemplate":"/private/:id"}`,
		"private attributes":     strings.TrimSuffix(telemetryStatusFixture, "}") + `,"attributes":{"private":"sentinel"}}`,
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			if _, ok := operatorTelemetryRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid telemetry row was accepted")
			}
		})
	}
}

func TestOperatorTelemetryReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 3)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(telemetryExporterFixture)}
		var next *string
		switch r.URL.Query().Get("cursor") {
		case "":
			cursor := "bound continuation"
			next = &cursor
		case "bound continuation":
			rows = []json.RawMessage{json.RawMessage(telemetrySummaryFixture)}
		case "invalid":
			rows = []json.RawMessage{json.RawMessage(telemetrySummaryFixture), json.RawMessage(`{"kind":"api_status","private":"sentinel"}`)}
		}
		data := OperatorPage[json.RawMessage]{SnapshotID: "telemetry-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: next, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "telemetry-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorTelemetry(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].Exporter == nil || first.NextCursor == nil {
		t.Fatalf("initial telemetry page failed: %v", err)
	}
	second, err := client.OperatorTelemetry(context.Background(), first.NextCursor)
	if err != nil || len(second.Rows) != 1 || second.Rows[0].Summary == nil || second.NextCursor != nil || second.SnapshotID != first.SnapshotID {
		t.Fatalf("continued telemetry page failed: %v", err)
	}
	bad := "invalid"
	partial, err := client.OperatorTelemetry(context.Background(), &bad)
	var responseErr *OperatorError
	if !errors.As(err, &responseErr) || responseErr.Stage != "response" || partial.Rows != nil || strings.Contains(err.Error(), "sentinel") {
		t.Fatal("malformed page exposed partial rows or raw data")
	}
	for _, want := range []string{"GET /api/operator/v2/telemetry?limit=25", "GET /api/operator/v2/telemetry?cursor=bound+continuation&limit=25", "GET /api/operator/v2/telemetry?cursor=invalid&limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("telemetry request = %s, want %s", got, want)
		}
	}
}

func TestOperatorTelemetryRecognizesCanonicalCoreErrors(t *testing.T) {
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
			_, err := client.OperatorTelemetry(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
		})
	}
}
