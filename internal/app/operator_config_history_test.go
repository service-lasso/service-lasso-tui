package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func configHistoryFormFixture() api.OperatorConfigForm {
	return api.OperatorConfigForm{ServiceID: "demo-api", DefinitionRevision: "definition-revision",
		ModelEpoch: "epoch", Fields: []api.OperatorField{}, Catalogs: []api.OperatorCatalog{},
		Availability: api.OperatorAvailability{Supported: true, Available: true}}
}

func configHistoryRevisionFixture(id, reason string) api.OperatorConfigRevision {
	value := reason
	return api.OperatorConfigRevision{RevisionID: id, CreatedAt: "2026-12-11T00:00:00.000Z",
		Actor: "test-actor", Reason: &value, PreviousHash: strings.Repeat("a", 64),
		CurrentHash: strings.Repeat("b", 64), ValidationStatus: "valid"}
}

func configHistoryBackupsFixture(extra bool) api.OperatorConfigBackups {
	revisions := []api.OperatorConfigRevision{
		configHistoryRevisionFixture("20261211-abcdef123456", "save-initial-to-second"),
	}
	if extra {
		revisions = append([]api.OperatorConfigRevision{
			configHistoryRevisionFixture("20261211-restore00000", "restore 20261211-abcdef123456"),
		}, revisions...)
	}
	return api.OperatorConfigBackups{ServiceID: "demo-api", Revisions: revisions,
		Page: api.OperatorConfigBackupsPage{}, CurrentHash: strings.Repeat("c", 64)}
}

func configHistoryDriftFixture() api.OperatorConfigDrift {
	return api.OperatorConfigDrift{ServiceID: "demo-api", CheckedAt: "2026-12-11T00:00:00.000Z",
		Configured: true, Summary: api.OperatorConfigDriftSummary{Total: 1, Unchanged: 1},
		Files: []api.OperatorConfigDriftFile{{Path: "app/config.json", Status: "unchanged"}}}
}

func configHistoryDiffFixture() api.OperatorConfigDiff {
	return api.OperatorConfigDiff{ServiceID: "demo-api", RevisionID: "20261211-abcdef123456",
		BackupHash: strings.Repeat("a", 64), CurrentHash: strings.Repeat("c", 64),
		Lines: []api.OperatorConfigDiffLine{
			{Kind: "context", Text: "alpha"},
			{Kind: "removed", Text: "Original configuration"},
			{Kind: "added", Text: "Second configuration\twith-tab"},
		}}
}

func configHistoryPlanFixture() api.OperatorConfigRestorePreview {
	id := "confirmation"
	phrase := "confirm service-configure " + strings.Repeat("0", 32)
	return api.OperatorConfigRestorePreview{PlanID: "mcp-plan-" + strings.Repeat("1", 32),
		ExpectedRevision: "definition-revision", RevisionID: "20261211-abcdef123456",
		BackupHash: strings.Repeat("a", 64), CurrentHash: strings.Repeat("c", 64),
		DiffSummary:  api.OperatorConfigRestoreSummary{Added: 2, Removed: 1},
		Confirmation: api.OperatorConfigRestoreConfirmation{Required: true, ID: &id, PhraseKey: &phrase},
		ExpiresAt:    "2026-12-11T00:05:00.000Z"}
}

func configHistoryOperationFixture() api.OperatorOperation {
	return api.OperatorOperation{OperationID: "operation", ServiceID: "demo-api", ActionID: "service_configure",
		Targets: []string{"demo-api"}, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: "2026-12-11T00:00:00.000Z", UpdatedAt: "2026-12-11T00:00:00.000Z",
		ExpiresAt: "2026-12-11T00:05:00.000Z"}
}

func configHistoryError(w http.ResponseWriter, status int, code string) {
	w.Header().Set("content-type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(map[string]any{
		"contractVersion": api.OperatorContract, "requestId": "request",
		"generatedAt": "2026-12-11T00:00:00.000Z",
		"error": map[string]any{"code": code, "messageKey": "operator.error." + code,
			"retryability": "new_preview", "fieldErrors": []any{}},
	})
}

func configHistoryAppHandler(t *testing.T, binding api.OperatorContext, previewStatus int, executes *atomic.Int32) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		encode := func(data any) {
			_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract,
				RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: data})
		}
		path := r.URL.Path
		switch {
		case strings.HasSuffix(r.URL.Path, "/action-form"):
			configHistoryError(w, 404, "not_found")
			return
		case path == "/api/operator/v2/reconciliation-context":
			_ = json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding})
		case path == "/api/operator/v2/services/demo-api/config/backups":
			encode(configHistoryBackupsFixture(executes.Load() > 0))
		case strings.HasSuffix(path, "/action-form"):
			configHistoryError(w, 404, "not_found")
		case path == "/api/operator/v2/services/demo-api/config/drift":
			encode(configHistoryDriftFixture())
		case path == "/api/operator/v2/services/demo-api/config-form":
			encode(configHistoryFormFixture())
		case path == "/api/operator/v2/services/demo-api/config/backups/20261211-abcdef123456/diff":
			encode(configHistoryDiffFixture())
		case path == "/api/operator/v2/services/demo-api/config/backups/20261211-abcdef123456/restore/preview":
			if previewStatus != 0 {
				configHistoryError(w, previewStatus, "revision_conflict")
				return
			}
			encode(configHistoryPlanFixture())
		case path == "/api/operator/v2/services/demo-api/config/backups/20261211-abcdef123456/restore/execute":
			executes.Add(1)
			encode(api.OperatorSubmission{Kind: "accepted", Operation: configHistoryOperationFixture()})
		default:
			t.Errorf("unexpected config history request %s", path)
			http.NotFound(w, r)
		}
	}
}

func configHistoryAppModel(t *testing.T, handler http.HandlerFunc) operatorModel {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	client, err := api.NewClient(server.URL, server.Client(), "token")
	if err != nil {
		t.Fatal(err)
	}
	_, discovery, _ := terminalRefreshFixture(t)
	form := configHistoryFormFixture()
	model := operatorModel{ctx: context.Background(), client: client, discovery: &discovery,
		journey: "config", configTab: 1, focus: 1, epoch: 1, request: 1, service: "demo-api",
		binding: selectedOperatorTestContext("a"), width: 120, height: 40, config: &form}
	model.acceptPageSelection(model.ticket())
	return model
}

func runConfigHistoryCommand(t *testing.T, model *operatorModel, command tea.Cmd) tea.Cmd {
	t.Helper()
	if command == nil {
		t.Fatal("config history command was not issued")
	}
	updated, next := model.Update(command())
	*model = updated.(operatorModel)
	return next
}

func TestOperatorConfigHistoryLoadsBackupsAndDiffWithEscapedLines(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := configHistoryAppModel(t, configHistoryAppHandler(t, binding, 0, &executes))
	runConfigHistoryCommand(t, &model, model.loadConfigHistory(nil))
	if !model.configHistory.Loaded || len(model.configHistory.Revisions) != 1 ||
		model.configHistory.Drift == nil || model.configHistory.CurrentHash != strings.Repeat("c", 64) {
		t.Fatalf("config history did not load: %+v", model.configHistory)
	}
	if !strings.Contains(model.View(), "Drift: total=1 unchanged=1") ||
		!strings.Contains(model.View(), "20261211-abcdef123456") {
		t.Fatal("config history view omitted drift or backup rows")
	}
	model.row = model.configHistoryBackupOffset()
	runConfigHistoryCommand(t, &model, model.loadConfigDiff("20261211-abcdef123456"))
	if model.configHistory.Diff == nil {
		t.Fatal("backup diff did not load")
	}
	rows := operatorConfigDiffRows(*model.configHistory.Diff)
	joined := strings.Join(rows, "\n")
	for _, want := range []string{"  alpha", "- Original configuration", "+ Second configuration\\twith-tab"} {
		if !strings.Contains(joined, want) {
			t.Fatalf("diff rows missing %q\n%s", want, joined)
		}
	}
	truncated := *model.configHistory.Diff
	truncated.Truncated = true
	if !strings.Contains(strings.Join(operatorConfigDiffRows(truncated), "\n"), "[truncated]") {
		t.Fatal("truncated diff was not disclosed")
	}
}

func TestOperatorConfigRestoreDeclineWrongPhraseSingleExecuteAndRefresh(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := configHistoryAppModel(t, configHistoryAppHandler(t, binding, 0, &executes))
	runConfigHistoryCommand(t, &model, model.loadConfigHistory(nil))
	model.row = model.configHistoryBackupOffset()

	prepare := func() {
		t.Helper()
		runConfigHistoryCommand(t, &model, model.beginConfigRestore("20261211-abcdef123456"))
		if model.configHistory.Restore == nil || model.configHistory.Restore.Plan == nil {
			t.Fatalf("restore preview did not open: %s", model.errorText)
		}
	}
	prepare()
	if !strings.Contains(model.View(), "Restore preview: backup 20261211-abcdef123456") ||
		!strings.Contains(model.View(), "Changes: +2 added, -1 removed") {
		t.Fatal("restore preview omitted revision or diff summary")
	}
	updated, command := model.Update(tea.KeyMsg{Type: tea.KeyEsc})
	model = updated.(operatorModel)
	if command != nil || model.configHistory.Restore != nil || executes.Load() != 0 {
		t.Fatal("declined restore sent an execute")
	}

	prepare()
	wrong := *model.configHistory.Restore.Plan.Confirmation.PhraseKey
	model.configHistory.Restore.Text = wrong[:len(wrong)-1] + "z"
	updated, command = model.Update(tea.KeyMsg{Type: tea.KeyEnter})
	model = updated.(operatorModel)
	if command != nil || executes.Load() != 0 || model.errorText == "" || model.configHistory.Restore == nil {
		t.Fatal("wrong restore phrase dispatched an execute")
	}

	phrase := *model.configHistory.Restore.Plan.Confirmation.PhraseKey
	model.configHistory.Restore.Text = phrase
	updated, command = model.Update(tea.KeyMsg{Type: tea.KeyEnter})
	model = updated.(operatorModel)
	if command == nil || !model.configHistory.Restore.Sent || executes.Load() != 0 {
		t.Fatal("confirmed restore did not dispatch once")
	}
	runConfigHistoryCommand(t, &model, command)
	if executes.Load() != 1 || model.operation == nil || model.operation.Operation.OperationID != "operation" ||
		model.configHistory.OperationID != "operation" || model.configHistory.Restore != nil {
		t.Fatalf("restore did not retain the exact operation: executes=%d model=%+v", executes.Load(), model.operation)
	}
	if cmd := model.submitConfigRestore(); cmd != nil || executes.Load() != 1 {
		t.Fatal("restore was submitted more than once")
	}

	outcome := "succeeded"
	settled := configHistoryOperationFixture()
	settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
	model.pollInFlight = true
	model.pollRequest++
	updated, pollCommand := model.Update(operatorPoll{Epoch: 1, Sequence: model.pollRequest, ID: "operation",
		Binding: binding, Readback: api.OperatorReadback{Operation: settled}})
	model = updated.(operatorModel)
	if pollCommand == nil || model.configHistory.OperationID != "" || model.operation == nil ||
		model.operation.Operation.Status != "succeeded" {
		t.Fatal("settled restore did not clear its refresh marker")
	}
	runConfigHistoryCommand(t, &model, model.reloadConfigHistory())
	if len(model.configHistory.Revisions) != 2 || model.config != nil && model.config.DefinitionRevision != "definition-revision" {
		t.Fatalf("restore refresh did not reload Config and history: %+v", model.configHistory.Revisions)
	}
}

func TestOperatorConfigRestoreStalePreviewShowsConflict(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := configHistoryAppModel(t, configHistoryAppHandler(t, binding, http.StatusConflict, &executes))
	runConfigHistoryCommand(t, &model, model.loadConfigHistory(nil))
	runConfigHistoryCommand(t, &model, model.beginConfigRestore("20261211-abcdef123456"))
	if model.configHistory.Restore != nil || executes.Load() != 0 {
		t.Fatal("stale restore preview was treated as executable")
	}
	if model.errorText == "" || !strings.Contains(model.View(), "Error:") {
		t.Fatal("stale restore conflict was not shown")
	}
}

func TestOperatorConfigHistoryUnsupportedRoute(t *testing.T) {
	binding := selectedOperatorTestContext("a")
	handler := func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/api/operator/v2/reconciliation-context" {
			_ = json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding})
			return
		}
		configHistoryError(w, http.StatusNotFound, "not_found")
	}
	model := configHistoryAppModel(t, handler)
	runConfigHistoryCommand(t, &model, model.loadConfigHistory(nil))
	if !model.configHistory.Unsupported || !strings.Contains(model.View(), "Core does not support config history") {
		t.Fatalf("404 history was not reported as unsupported: %s", model.errorText)
	}
}

func TestPhraseEditorsDropControlRunesAndClearOnCtrlU(t *testing.T) {
	if got := printablePhraseRunes([]rune("a\x00b\x15c\u007fd")); got != "abcd" {
		t.Fatalf("control runes were kept: %q", got)
	}
	m := operatorModel{}
	m.configHistory.Restore = &operatorConfigRestore{Text: "stale"}
	m.configRestoreKey(tea.KeyMsg{Type: tea.KeyCtrlU})
	if m.configHistory.Restore.Text != "" {
		t.Fatalf("Ctrl+U did not clear the phrase: %q", m.configHistory.Restore.Text)
	}
	m.configRestoreKey(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("x\x00y")})
	if m.configHistory.Restore.Text != "xy" {
		t.Fatalf("NUL rune entered the phrase: %q", m.configHistory.Restore.Text)
	}
}
