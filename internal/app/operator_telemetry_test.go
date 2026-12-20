package app

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorTelemetryRowsDisplayExporterCountersAndBuckets(t *testing.T) {
	interval, code := 60000, 204
	attempt, lastStatus := "2026-12-07T00:00:00.000Z", "sent"
	rows := []api.OperatorTelemetryRow{
		{Exporter: &api.OperatorTelemetryExporter{Status: "configured", ExportMode: "dry_run",
			ContinuousStatus: "running", EndpointConfigured: true, HeadersConfigured: true,
			InFlight: false, IntervalMs: &interval, LastAttemptAt: &attempt, LastStatus: &lastStatus,
			ExporterStatusCode: &code}},
		{Exporter: &api.OperatorTelemetryExporter{Status: "disabled", ExportMode: "disabled", ContinuousStatus: "disabled"}},
		{Summary: &api.OperatorTelemetrySummary{Capacity: 256, RetainedCount: 10, DroppedCount: 2,
			TotalObservedCount: 12, MutatingCount: 3, ServiceCount: 1, SignalCount: 4}},
		{Status: &api.OperatorTelemetryStatus{Bucket: "2xx", Count: 8}},
		{Latency: &api.OperatorTelemetryLatency{Bucket: "lt_50ms", Count: 5}},
	}
	view := strings.Join(operatorTelemetryRows(rows), "\n")
	for _, line := range []string{
		"Exporter: configured · mode dry_run · continuous running",
		"Endpoint configured: yes · headers configured: yes · in flight: no",
		"Interval: 60000ms",
		"Last attempt: 2026-12-07T00:00:00.000Z · sent · HTTP 204",
		"Exporter: disabled · mode disabled · continuous disabled",
		"Interval: not configured",
		"Last attempt: never",
		"API requests: 10 retained of 256 capacity",
		"2 dropped · 12 observed · 3 mutating",
		"Services: 1 · signals: 4",
		"HTTP 2xx: 8",
		"Latency lt_50ms: 5",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing telemetry data %q", line)
		}
	}
	if empty := operatorTelemetryRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorTelemetryReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required", RequestID: "private-sentinel"}, "Telemetry sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied", RequestID: "private-sentinel"}, "Telemetry access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Telemetry projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound, Route: "private-sentinel"}, "This Core does not expose the Telemetry projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Telemetry snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Telemetry snapshot is stale. Press F5/Ctrl+R to refresh.", true},
		{&api.OperatorPublicError{Code: "source_replaced"}, "Telemetry snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Telemetry source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
		{errors.New("private-sentinel"), "Telemetry read failed. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorTelemetryReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified Telemetry failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}

func TestOperatorTelemetryEmptyStaleAndDeniedReadsStayDistinct(t *testing.T) {
	const source = "API requests: 10 retained of 256 capacity"
	outcome := "populated"
	next := "continuation"
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/operator/v2/telemetry" || r.Method != http.MethodGet || r.URL.Query().Get("limit") != "25" {
			t.Error("unexpected telemetry read")
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		switch outcome {
		case "denied":
			w.WriteHeader(http.StatusForbidden)
			_, _ = w.Write([]byte(`{"private":"private-response-sentinel"}`))
			return
		case "unavailable":
			w.WriteHeader(http.StatusServiceUnavailable)
			_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"source_unavailable","messageKey":"operator.error.source_unavailable","retryability":"read_retry","fieldErrors":[]}}`))
			return
		}
		page := api.OperatorPage[json.RawMessage]{
			SnapshotID: "snapshot", SourceRevision: "revision", ExpiresAt: "2099-12-07T00:00:00.000Z",
			Rows: []json.RawMessage{},
		}
		if outcome == "populated" {
			page.Rows = append(page.Rows, json.RawMessage(`{"kind":"api_summary","rowId":"telemetry-api-summary","scope":"runtime","observedAt":"2026-12-07T00:00:00.000Z","capacity":256,"retainedCount":10,"droppedCount":2,"totalObservedCount":12,"mutatingCount":3,"serviceCount":1,"signalCount":4}`))
			page.NextCursor = &next
		}
		_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[json.RawMessage]]{
			ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-07T00:00:00.000Z", Data: page,
		})
	}))
	defer handler.Close()
	client, err := api.NewClient(handler.URL, handler.Client(), "")
	if err != nil {
		t.Fatal(err)
	}
	_, discovery, _ := terminalRefreshFixture(t)
	model := operatorModel{
		ctx: context.Background(), client: client, discovery: &discovery, journey: "telemetry",
		focus: 1, width: 80, height: 24,
	}
	if strings.Contains(model.View(), "no rows") {
		t.Fatal("unloaded page was declared empty")
	}
	read := func() {
		t.Helper()
		cmd := model.load(nil)
		if cmd == nil {
			t.Fatal("missing telemetry read")
		}
		updated, _ := model.Update(cmd())
		model = updated.(operatorModel)
	}
	read()
	if !strings.Contains(model.View(), source) || model.nextCursor() == nil {
		t.Fatal("populated page lost rows or continuation")
	}
	model.telemetry.Expiry = "2000-12-07T00:00:00.000Z"
	if model.nextCursor() != nil || !strings.Contains(model.View(), "stale; retained rows") {
		t.Fatal("expired page suggested continuation")
	}
	outcome = "unavailable"
	read()
	if view := model.View(); !strings.Contains(view, "Core Telemetry source unavailable.") ||
		!strings.Contains(view, source) || strings.Contains(view, "no rows") {
		t.Fatal("source failure did not retain a distinct stale observation")
	}
	outcome = "denied"
	read()
	if view := model.View(); !strings.Contains(view, "Telemetry access denied.") ||
		strings.Contains(view, source) || strings.Contains(view, "private-response-sentinel") ||
		strings.Contains(view, "no rows") || model.pageSelectionCurrent() || len(model.telemetry.Rows) != 0 {
		t.Fatal("denied page retained or disclosed data")
	}
	outcome = "empty"
	read()
	if !strings.Contains(model.View(), "complete; no rows") || len(model.rowLines()) != 0 {
		t.Fatal("valid empty observation did not render distinctly")
	}
}
