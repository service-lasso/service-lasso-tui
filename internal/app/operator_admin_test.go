package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorAdminNavigatesWithoutDiscoveryCapabilityIDs(t *testing.T) {
	_, discovery, _ := terminalRefreshFixture(t)
	if !discovery.Valid() {
		t.Fatal("fixture must use the closed discovery contract")
	}
	model := operatorModel{
		ctx: context.Background(), journey: "security", discovery: &discovery, focus: 1,
	}
	updated, _ := model.Update(tea.KeyMsg{Type: tea.KeyTab})
	model = updated.(operatorModel)
	if !model.railFocused {
		t.Fatal("Tab did not focus the Views tree")
	}
	for _, journey := range []string{"register", "secrets_broker", "telemetry", "routes", "installed", "network", "mcp", "security"} {
		updated, read := model.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("[")})
		model = updated.(operatorModel)
		if model.journey != journey || read == nil || !model.loading || !model.railFocused {
			t.Fatalf("L1 bracket did not start the %s projection read in Views", journey)
		}
	}
	model.invalidate()
}

func TestOperatorAdminEmptyStaleAndDeniedReadsStayDistinct(t *testing.T) {
	const source = "Service observed in Core"
	outcome := "populated"
	next := "continuation"
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/operator/v2/installed" || r.Method != http.MethodGet || r.URL.Query().Get("limit") != "25" {
			t.Error("unexpected admin read")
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
		page := api.OperatorPage[api.OperatorInstalledRow]{
			SnapshotID: "snapshot", SourceRevision: "revision", ExpiresAt: "2099-12-07T00:00:00.000Z",
			Rows: []api.OperatorInstalledRow{},
		}
		if outcome == "populated" {
			page.Rows = append(page.Rows, api.OperatorInstalledRow{RowID: "observed", ServiceID: "observed", Name: source, Role: "service"})
			page.NextCursor = &next
		}
		_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorInstalledRow]]{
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
		ctx: context.Background(), client: client, discovery: &discovery, journey: "installed",
		focus: 1, width: 80, height: 24,
	}
	if strings.Contains(model.View(), "no rows") {
		t.Fatal("unloaded page was declared empty")
	}
	read := func() {
		t.Helper()
		cmd := model.load(nil)
		if cmd == nil {
			t.Fatal("missing installed read")
		}
		updated, _ := model.Update(cmd())
		model = updated.(operatorModel)
	}
	read()
	if !strings.Contains(model.View(), source) || model.nextCursor() == nil {
		t.Fatal("populated page lost rows or continuation")
	}
	model.installed.Expiry = "2000-12-07T00:00:00.000Z"
	if model.nextCursor() != nil || !strings.Contains(model.View(), "stale; retained rows") {
		t.Fatal("expired page suggested continuation")
	}
	outcome = "unavailable"
	read()
	if view := model.View(); !strings.Contains(view, "Core Installed source unavailable.") ||
		!strings.Contains(view, source) || strings.Contains(view, "no rows") {
		t.Fatal("source failure did not retain a distinct stale observation")
	}
	outcome = "denied"
	read()
	if view := model.View(); !strings.Contains(view, "Installed access denied.") ||
		strings.Contains(view, source) || strings.Contains(view, "private-response-sentinel") ||
		strings.Contains(view, "no rows") || model.pageSelectionCurrent() || len(model.installed.Rows) != 0 {
		t.Fatal("denied page retained or disclosed data")
	}
	outcome = "empty"
	read()
	if !strings.Contains(model.View(), "complete; no rows") || len(model.rowLines()) != 0 {
		t.Fatal("valid empty observation did not render distinctly")
	}
}
