package app

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestLogTailAdmitsHTTPWindowsWithoutMixingSnapshotHandles(t *testing.T) {
	windows := [][2]int{{0, 25}, {10, 35}, {100, 125}}
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != "GET" || r.URL.Path != "/api/operator/v2/services/root/logs" || r.URL.Query().Has("cursor") {
			t.Error("unexpected tail transport", r.Method, r.URL.Path)
		}
		window := windows[reads]
		reads++
		rows := logBufferRows(window[0], window[1])
		for i := range rows {
			rows[i].ServiceID = "root"
			rows[i].Stream = "stdout"
			rows[i].Time = "2026-12-15T02:00:00.000Z"
		}
		page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: fmt.Sprint("snapshot-", reads), SourceRevision: fmt.Sprint("source-", reads), ExpiresAt: "2099-12-15T02:00:00.000Z", Rows: rows}
		json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorLogRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T02:00:00.000Z", Data: page})
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "synthetic-read-only")
	if err != nil {
		t.Fatal(err)
	}
	m := operatorModel{ctx: context.Background(), client: client, epoch: 1, service: "root", journey: "logs", focus: 1, width: 120, height: 36, binding: selectedOperatorTestContext("a"), discovery: &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{ID: "read_logs", Availability: api.OperatorAvailability{Supported: true, Available: true}}}}}
	for i, want := range []int{25, 35, 25} {
		command := m.load(nil)
		loaded := command().(operatorLoaded)
		if loaded.Err != nil {
			t.Fatal(loaded.Err)
		}
		updated, _ := m.Update(loaded)
		m = updated.(operatorModel)
		if len(m.logViewerRows()) != want || len(m.logs.Rows) != 25 || m.logs.Snapshot != fmt.Sprint("snapshot-", i+1) {
			t.Fatal("tail mixed snapshot data", i, len(m.logViewerRows()), m.logs.Snapshot)
		}
	}
	if !m.logViewer.Tail.Gap || !strings.Contains(m.View(), "continuity unavailable") {
		t.Fatal("disjoint source hid gap", m.View())
	}
	denied := operatorLoaded{Ticket: m.ticket(), Err: &api.OperatorError{Status: 403}}
	updated, _ := m.Update(denied)
	m = updated.(operatorModel)
	if len(m.logViewerRows()) != 0 || strings.Contains(m.View(), "repeated message") {
		t.Fatal("denied read exposed retained tail")
	}
}
