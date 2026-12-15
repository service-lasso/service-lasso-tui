package app

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestLogFollowBracketsActorBeforePublishingTail(t *testing.T) {
	logs, contexts := 0, 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method != "GET" {
			t.Fatal("follow attempted a mutation")
		}
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			contexts++
			binding := selectedOperatorTestContext("a")
			if logs > 0 {
				binding = selectedOperatorTestContext("b")
			}
			json.NewEncoder(w).Encode(map[string]any{"contractVersion": "service-lasso-durable-reconciliation-context.v1", "context": binding})
		case "/api/operator/v2/services/root/logs":
			logs++
			row := api.OperatorLogRow{RowID: "new", ServiceID: "root", Stream: "stdout", RunID: "run", Time: "2026-12-15T02:00:00.000Z", Text: "foreign actor row"}
			page := api.OperatorPage[api.OperatorLogRow]{SnapshotID: "new", SourceRevision: "new", ExpiresAt: "2099-12-15T02:00:00.000Z", Rows: []api.OperatorLogRow{row}}
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorLogRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T02:00:00.000Z", Data: page})
		default:
			t.Fatal("unexpected follow route", r.URL.Path)
		}
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "synthetic-read-only")
	if err != nil {
		t.Fatal(err)
	}
	m := logsFollowTestModel()
	m.service = "root"
	m.client = client
	m.ctx = context.Background()
	m.acceptPageSelection(m.ticket())
	m.initializeLogFollow()
	updated, command := m.acceptFollowTickAt(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer}, time.Now())
	m = updated
	batch := command().(tea.BatchMsg)
	loaded := batch[0]().(operatorLoaded)
	var cause *api.OperatorError
	if !errors.As(loaded.Err, &cause) || cause.Stage != "context" || logs != 1 || contexts != 2 {
		t.Fatal("tail lacked actor bracket", loaded.Err, logs, contexts)
	}
	next, _ := m.Update(loaded)
	m = next.(operatorModel)
	if len(m.logViewerRows()) != 0 || len(m.receivedFailures) != 1 || !errors.Is(m.receivedFailures[0].Err, loaded.Err) {
		t.Fatal("changed actor published data or lost original failure")
	}
}
