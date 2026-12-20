package app

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func catalogAppSelection() api.OperatorCatalogSelection {
	return api.OperatorCatalogSelection{
		PackageID: "different-package", Version: "v1", AssetName: "service.zip",
		Source: "fixture/fixture", SHA256: strings.Repeat("a", 64),
		ServiceID: "catalog-service", ServiceVersion: "1.0.0",
	}
}

func catalogAppAvailability(available bool) api.OperatorCatalogAvailability {
	a := api.OperatorAvailability{Supported: true, Available: available}
	if !available {
		reason := "dependency_blocked"
		a.ReasonCode = &reason
	}
	return api.OperatorCatalogAvailability{
		ActionID: "service_install", ExpectedRevision: "catalog-revision",
		Selection: catalogAppSelection(), Availability: a, ConfirmationPolicy: "required",
	}
}

func catalogAppPreview() api.OperatorCatalogPreview {
	soon := time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z")
	id := "confirmation"
	phrase := "confirm service-install " + strings.Repeat("a", 32)
	return api.OperatorCatalogPreview{
		Scope: "catalog", ActionID: "service_install", PlanID: "plan", ExpectedRevision: "catalog-revision",
		Generation: "generation", Selection: catalogAppSelection(), Targets: []string{"catalog-service"},
		Effects:      []string{"catalog_install"},
		Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &soon},
		ExpiresAt:    soon,
	}
}

func catalogAppOperation() api.OperatorOperation {
	now := time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	soon := time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z")
	return api.OperatorOperation{OperationID: "operation", ActionID: "service_install", ServiceID: "catalog-service",
		Targets: []string{"catalog-service"}, Status: "running", Phase: "executing", CorrelationID: "correlation",
		CreatedAt: now, UpdatedAt: now, ExpiresAt: soon}
}

func catalogAppModel(t *testing.T, handler http.HandlerFunc, available bool, executeError bool) operatorModel {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	client, err := api.NewClient(server.URL, server.Client(), "token")
	if err != nil {
		t.Fatal(err)
	}
	_, discovery, _ := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	model := operatorModel{
		ctx: context.Background(), client: client, discovery: &discovery, journey: "catalog",
		focus: 1, row: 0, epoch: 1, request: 1, binding: binding, width: 120, height: 40,
		catalog: operatorPageState[api.OperatorCatalogRow]{
			Snapshot: "snapshot", Revision: "revision", Complete: true,
			Rows: []api.OperatorCatalogRow{{RowID: "different-package", PackageID: "different-package",
				DisplayName: "Catalog service", Category: "databases", Approved: true}},
		},
	}
	model.acceptPageSelection(model.ticket())
	return model
}

func catalogAppHandler(t *testing.T, binding api.OperatorContext, available, executeError bool, executes *atomic.Int32) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		encode := func(data any) {
			_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract,
				RequestID: "request", GeneratedAt: time.Now().UTC().Format("2006-01-02T15:04:05.000Z"), Data: data})
		}
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			_ = json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", binding})
		case "/api/operator/v2/catalog/different-package/install/availability":
			encode(catalogAppAvailability(available))
		case "/api/operator/v2/catalog/different-package/install/preview":
			encode(catalogAppPreview())
		case "/api/operator/v2/catalog/different-package/install/execute":
			executes.Add(1)
			if executeError {
				w.WriteHeader(http.StatusConflict)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"binding_stale","messageKey":"operator.error.binding_stale","retryability":"new_preview","fieldErrors":[]}}`))
				return
			}
			encode(api.OperatorSubmission{Kind: "accepted", Operation: catalogAppOperation()})
		case "/api/operator/v2/catalog":
			encode(api.OperatorPage[api.OperatorCatalogRow]{SnapshotID: "snapshot", SourceRevision: "revision",
				ExpiresAt: time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z"),
				Rows: []api.OperatorCatalogRow{{RowID: "different-package", PackageID: "different-package",
					DisplayName: "Catalog service", Category: "databases", Approved: true, Installed: true,
					ServiceID: stringPointer("catalog-service"), InstalledVersion: stringPointer("1.0.0")}}})
		case "/api/operator/v2/installed":
			encode(api.OperatorPage[api.OperatorInstalledRow]{SnapshotID: "snapshot", SourceRevision: "revision",
				ExpiresAt: time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z"),
				Rows: []api.OperatorInstalledRow{{RowID: "catalog-service", ServiceID: "catalog-service",
					Name: "Catalog service", Role: "service", Installed: true, Configured: false, Running: false}}})
		case "/api/operator/v2/operations/operation":
			settled := catalogAppOperation()
			outcome := "succeeded"
			settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
			encode(api.OperatorReadback{Operation: settled})
		case "/api/operator/v2/services/catalog-service":
			w.WriteHeader(http.StatusNotFound)
		default:
			t.Errorf("unexpected catalog flow request %s", r.URL.Path)
			http.NotFound(w, r)
		}
	}
}

func stringPointer(value string) *string { return &value }

func prepareCatalogInstall(t *testing.T, model *operatorModel) {
	t.Helper()
	command := model.beginCatalogInstall()
	if command == nil {
		t.Fatal("catalog install did not start")
	}
	updated, _ := model.Update(command())
	*model = updated.(operatorModel)
	if model.catalogInstall == nil || model.catalogInstall.Preview == nil {
		t.Fatalf("catalog preview was not retained: %+v", model.catalogInstall)
	}
}

func TestOperatorCatalogRowsRenderInstalledState(t *testing.T) {
	rows := []api.OperatorCatalogRow{
		{RowID: "pkg", PackageID: "pkg", DisplayName: "Pack", Category: "databases", Approved: true},
		{RowID: "done", PackageID: "done", DisplayName: "Done", Category: "tools", Approved: true,
			Installed: true, ServiceID: stringPointer("done-service"), InstalledVersion: stringPointer("2.0.0")},
	}
	view := strings.Join(operatorCatalogRows(rows), "\n")
	for _, want := range []string{"pkg: Pack [databases] · not installed", "done: Done [tools] · installed as done-service (2.0.0)"} {
		if !strings.Contains(view, want) {
			t.Fatalf("catalog rows missing %q\n%s", want, view)
		}
	}
}

func TestOperatorCatalogInstallDeclineSendsNoExecute(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := catalogAppModel(t, catalogAppHandler(t, binding, true, false, &executes), true, false)
	prepareCatalogInstall(t, &model)
	if !strings.Contains(model.View(), "Archive SHA-256: "+strings.Repeat("a", 64)) ||
		!strings.Contains(model.View(), "Target service: catalog-service") ||
		!strings.Contains(model.View(), "Source: fixture/fixture") {
		t.Fatal("catalog review omitted the release, source, target or archive hash")
	}
	updated, _ := model.Update(tea.KeyMsg{Type: tea.KeyEsc})
	model = updated.(operatorModel)
	if model.catalogInstall != nil || executes.Load() != 0 {
		t.Fatal("declining the catalog preview executed an install")
	}
}

func TestOperatorCatalogInstallConfirmsExecutesAndPollsReadback(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := catalogAppModel(t, catalogAppHandler(t, binding, true, false, &executes), true, false)
	prepareCatalogInstall(t, &model)
	phrase := *model.catalogInstall.Preview.Confirmation.PhraseKey
	wrong := phrase[:len(phrase)-1] + "z"
	model.catalogInstall.Text = wrong
	if cmd := model.submitCatalogInstall(); cmd != nil || executes.Load() != 0 {
		t.Fatal("incorrect catalog phrase dispatched an execute")
	}
	model.catalogInstall.Text = phrase
	updated, command := model.Update(tea.KeyMsg{Type: tea.KeyEnter})
	model = updated.(operatorModel)
	if command == nil || !model.catalogInstall.Sent || executes.Load() != 0 {
		t.Fatal("confirmed catalog preview did not dispatch")
	}
	updated, next := model.Update(command())
	model = updated.(operatorModel)
	if executes.Load() != 1 || model.operation == nil || model.operation.Operation.OperationID != "operation" ||
		model.catalogInstall != nil || model.catalogInstallOperationID != "operation" || next == nil {
		t.Fatalf("catalog execute did not retain the exact operation: %+v", model.operation)
	}
	outcome := "succeeded"
	settled := catalogAppOperation()
	settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
	model.pollInFlight = true
	model.pollRequest++
	updated, pollCommand := model.Update(operatorPoll{Epoch: 1, Sequence: model.pollRequest, ID: "operation",
		Binding: binding, Readback: api.OperatorReadback{Operation: settled}})
	model = updated.(operatorModel)
	if model.catalogInstallOperationID != "" || pollCommand == nil ||
		model.operation == nil || model.operation.Operation.Status != "succeeded" {
		t.Fatal("settled catalog operation did not clear its refresh marker or update readback")
	}
	reload := model.reloadCatalogInstall()
	if reload == nil {
		t.Fatal("catalog refresh was not available after settlement")
	}
	updated, _ = model.Update(reload())
	model = updated.(operatorModel)
	if len(model.catalog.Rows) != 1 || !model.catalog.Rows[0].Installed ||
		len(model.installed.Rows) != 1 || !model.installed.Rows[0].Installed {
		t.Fatal("catalog refresh did not update catalog and Installed state")
	}
}

func TestOperatorCatalogInstallFailureStaysUnconfirmed(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := catalogAppModel(t, catalogAppHandler(t, binding, true, true, &executes), true, true)
	prepareCatalogInstall(t, &model)
	model.catalogInstall.Text = *model.catalogInstall.Preview.Confirmation.PhraseKey
	updated, command := model.Update(tea.KeyMsg{Type: tea.KeyEnter})
	model = updated.(operatorModel)
	if command == nil {
		t.Fatal("confirmed catalog preview did not dispatch")
	}
	updated, _ = model.Update(command())
	model = updated.(operatorModel)
	if executes.Load() != 1 || model.operation != nil || model.errorText == "" ||
		model.catalogInstall == nil || model.catalogInstall.Sent {
		t.Fatal("catalog install failure was presented as success")
	}
}

func TestOperatorCatalogUnavailableAvailabilitySendsNoExecute(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := catalogAppModel(t, catalogAppHandler(t, binding, false, false, &executes), false, false)
	command := model.beginCatalogInstall()
	if command != nil {
		updated, _ := model.Update(command())
		model = updated.(operatorModel)
	}
	if model.catalogInstall == nil || model.catalogInstall.Preview != nil ||
		!strings.Contains(model.View(), "Catalog install unavailable: dependencies blocked") {
		t.Fatal("unavailable catalog availability was not shown distinctly")
	}
	if cmd := model.catalogInstallKey(tea.KeyMsg{Type: tea.KeyEnter}); cmd != nil || executes.Load() != 0 {
		t.Fatal("unavailable catalog install dispatched an execute")
	}
}

func TestOperatorCatalogReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "permission_denied"}, "Catalog access denied.", true},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Catalog source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Catalog snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorCatalogReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified catalog failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}

func TestOperatorSecretsBrokerRowsNeverShowValues(t *testing.T) {
	rows := []api.OperatorSecretsBrokerRow{{RowID: "service/example/alpha", Provider: "local-store",
		Namespace: "service/example", Ref: "service/example/alpha", Status: "present",
		ServiceIDs: []string{"consumer"}}}
	view := strings.Join(operatorSecretsBrokerRows(rows), "\n")
	for _, want := range []string{"service/example/alpha [present]", "Provider: local-store", "Namespace: service/example", "Consuming services: consumer"} {
		if !strings.Contains(view, want) {
			t.Fatalf("broker rows missing %q\n%s", want, view)
		}
	}
	if strings.Contains(strings.ToLower(view), "value") {
		t.Fatal("broker rendering mentioned secret values")
	}
}

func TestOperatorSecretsBrokerReadFailureIsFinite(t *testing.T) {
	if got, clear := operatorSecretsBrokerReadFailure(&api.OperatorPublicError{Code: "source_unavailable"}); got != "Core Secrets Broker source unavailable. Press F5/Ctrl+R to retry." || clear {
		t.Fatalf("unexpected broker failure classification %q clear %t", got, clear)
	}
	if got, clear := operatorSecretsBrokerReadFailure(&api.OperatorPublicError{Code: "permission_denied"}); got != "Secrets Broker access denied." || !clear {
		t.Fatalf("unexpected broker denial classification %q clear %t", got, clear)
	}
}

type instancePickerConnections struct {
	configured  map[string]bool
	switchCalls int
}

func (c *instancePickerConnections) Names() []string { return nil }
func (c *instancePickerConnections) Current() string { return "" }
func (c *instancePickerConnections) Switch(string) (*api.Client, error) {
	c.switchCalls++
	return nil, nil
}
func (c *instancePickerConnections) SwitchInstance(string) (*api.Client, error) {
	c.switchCalls++
	return nil, nil
}
func (c *instancePickerConnections) HasInstanceProfile(baseURL string) bool {
	return c.configured[baseURL]
}

func TestOperatorInstancesPickerRejectsNullEndpointAndRendersReason(t *testing.T) {
	rows := []api.OperatorInstanceRow{
		{ID: "sl_0123456789abcdef", Name: "Service Lasso (sl_0123456789abcdef)", Status: "active", BaseURL: stringPointer("http://127.0.0.1:17883")},
		{ID: "sl_fedcba9876543210", Name: "Service Lasso (sl_fedcba9876543210)", Status: "stale"},
	}
	connections := &instancePickerConnections{configured: map[string]bool{"http://127.0.0.1:17883": true}}
	view := strings.Join(operatorInstancesRows(rows, connections), "\n")
	if !strings.Contains(view, "not selectable: no unambiguous loopback endpoint") || !strings.Contains(view, "http://127.0.0.1:17883") {
		t.Fatalf("instances rendering lost selectable/null states\n%s", view)
	}
	binding := selectedOperatorTestContext("a")
	model := operatorModel{epoch: 1, focus: 1, journey: "instances", row: 1, binding: binding, connections: connections,
		instances: operatorPageState[api.OperatorInstanceRow]{Snapshot: "snapshot", Rows: rows}}
	model.acceptPageSelection(model.ticket())
	if cmd := model.selectInstance(); cmd != nil || model.warning == "" || connections.switchCalls != 0 {
		t.Fatal("null-endpoint instance was selectable")
	}
}

func TestOperatorInstancesPickerMarksInstanceWithoutProfileUnselectable(t *testing.T) {
	rows := []api.OperatorInstanceRow{
		{ID: "sl_0123456789abcdef", Name: "Service Lasso (sl_0123456789abcdef)", Status: "active", BaseURL: stringPointer("http://127.0.0.1:19003")},
	}
	connections := &instancePickerConnections{configured: map[string]bool{}}
	view := strings.Join(operatorInstancesRows(rows, connections), "\n")
	if !strings.Contains(view, "not selectable: "+operatorInstanceNoProfileReason) {
		t.Fatalf("instances rendering lost the missing-profile reason\n%s", view)
	}
	binding := selectedOperatorTestContext("a")
	model := operatorModel{epoch: 1, focus: 1, journey: "instances", row: 0, binding: binding, connections: connections,
		instances: operatorPageState[api.OperatorInstanceRow]{Snapshot: "snapshot", Rows: rows}}
	model.acceptPageSelection(model.ticket())
	if cmd := model.selectInstance(); cmd != nil || !strings.Contains(model.warning, operatorInstanceNoProfileReason) || connections.switchCalls != 0 {
		t.Fatal("instance without a configured profile was selectable")
	}
}

func TestOperatorInstancesReadFailureIsFinite(t *testing.T) {
	if got, clear := operatorInstancesReadFailure(&api.OperatorPublicError{Code: "permission_denied"}); !strings.Contains(got, "local operator") || !clear {
		t.Fatalf("unexpected instances denial classification %q clear %t", got, clear)
	}
}

func TestOperatorCatalogExecuteUnknownOutcomeKeepsRetainedWarning(t *testing.T) {
	preview := catalogAppPreview()
	model := operatorModel{epoch: 1, binding: selectedOperatorTestContext("a"), catalogInstall: &operatorCatalogInstall{
		PackageID: preview.Selection.PackageID, Preview: &preview, Sent: true,
	}}
	ticket := model.ticket()
	model.catalogInstall.Ticket = ticket
	updated, _ := model.Update(operatorCatalogSubmitted{Epoch: 1, Binding: model.binding, Ticket: ticket,
		Preview: preview, Err: &api.OperatorSubmissionFailure{Dispatched: true, Cause: io.ErrUnexpectedEOF}})
	model = updated.(operatorModel)
	if model.operation != nil || !strings.Contains(model.warning, "UNKNOWN") || model.catalogInstall == nil {
		t.Fatal("dispatched catalog failure was not retained as an unknown outcome")
	}
}

func TestOperatorSecretsBrokerEmptyStaleAndDeniedReadsStayDistinct(t *testing.T) {
	const source = "service/example/alpha"
	outcome := "populated"
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/api/operator/v2/secrets-broker" || r.Method != http.MethodGet || r.URL.Query().Get("limit") != "25" {
			t.Error("unexpected broker read")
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
		page := api.OperatorPage[api.OperatorSecretsBrokerRow]{SnapshotID: "snapshot", SourceRevision: "revision",
			ExpiresAt: "2099-12-07T00:00:00.000Z", Rows: []api.OperatorSecretsBrokerRow{}}
		if outcome == "populated" {
			page.Rows = append(page.Rows, api.OperatorSecretsBrokerRow{RowID: source, Provider: "local-store",
				Namespace: "service/example", Ref: source, Status: "present", ServiceIDs: []string{}})
		}
		_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorSecretsBrokerRow]]{
			ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-07T00:00:00.000Z", Data: page})
	}))
	defer handler.Close()
	client, err := api.NewClient(handler.URL, handler.Client(), "")
	if err != nil {
		t.Fatal(err)
	}
	_, discovery, _ := terminalRefreshFixture(t)
	model := operatorModel{ctx: context.Background(), client: client, discovery: &discovery,
		journey: "secrets_broker", focus: 1, width: 80, height: 24, epoch: 1}
	read := func() {
		t.Helper()
		cmd := model.load(nil)
		if cmd == nil {
			t.Fatal("missing broker read")
		}
		updated, _ := model.Update(cmd())
		model = updated.(operatorModel)
	}
	read()
	if !strings.Contains(model.View(), source) {
		t.Fatal("populated broker page lost its rows")
	}
	model.secretsBroker.Expiry = "2000-12-07T00:00:00.000Z"
	if !strings.Contains(model.View(), "stale; retained rows") {
		t.Fatal("expired broker page did not render stale")
	}
	outcome = "unavailable"
	read()
	if view := model.View(); !strings.Contains(view, "Core Secrets Broker source unavailable.") || !strings.Contains(view, source) {
		t.Fatal("broker source failure did not retain a distinct stale observation")
	}
	outcome = "denied"
	read()
	if view := model.View(); !strings.Contains(view, "Secrets Broker access denied.") ||
		strings.Contains(view, source) || strings.Contains(view, "private-response-sentinel") || len(model.secretsBroker.Rows) != 0 {
		t.Fatal("denied broker page retained or disclosed data")
	}
	outcome = "empty"
	read()
	if !strings.Contains(model.View(), "complete; no rows") || len(model.rowLines()) != 0 {
		t.Fatal("valid empty broker observation did not render distinctly")
	}
}

type ambiguousInstanceConnections struct {
	instancePickerConnections
	matches []string
}

func (c *ambiguousInstanceConnections) InstanceProfileMatch(string) (string, []string) {
	return "", c.matches
}

type namedInstanceConnections struct {
	instancePickerConnections
}

func (c *namedInstanceConnections) InstanceProfileMatch(string) (string, []string) {
	return "admin\x1b[31m", []string{"admin\x1b[31m"}
}

func TestOperatorInstancesPickerRefusesAmbiguousProfiles(t *testing.T) {
	rows := []api.OperatorInstanceRow{
		{ID: "sl_0123456789abcdef", Name: "Service Lasso (sl_0123456789abcdef)", Status: "active", BaseURL: stringPointer("http://127.0.0.1:19002")},
	}
	connections := &ambiguousInstanceConnections{matches: []string{"admin", "viewer"}}
	view := strings.Join(operatorInstancesRows(rows, connections), "\n")
	if !strings.Contains(view, "not selectable: "+operatorInstanceAmbiguousReason+" (admin, viewer)") {
		t.Fatalf("ambiguous profiles not explained\n%s", view)
	}
	model := operatorModel{epoch: 1, focus: 1, journey: "instances", row: 0, binding: selectedOperatorTestContext("a"), connections: connections,
		instances: operatorPageState[api.OperatorInstanceRow]{Snapshot: "snapshot", Rows: rows}}
	model.acceptPageSelection(model.ticket())
	if cmd := model.selectInstance(); cmd != nil || !strings.Contains(model.warning, operatorInstanceAmbiguousReason) || connections.switchCalls != 0 {
		t.Fatal("ambiguous instance was selectable")
	}
}

func TestOperatorInstancesPickerShowsEscapedProfileName(t *testing.T) {
	rows := []api.OperatorInstanceRow{
		{ID: "sl_0123456789abcdef", Name: "Service Lasso (sl_0123456789abcdef)", Status: "active", BaseURL: stringPointer("http://127.0.0.1:19002")},
	}
	view := strings.Join(operatorInstancesRows(rows, &namedInstanceConnections{}), "\n")
	if !strings.Contains(view, "profile admin\\x1b[31m") || strings.Contains(view, "\x1b") {
		t.Fatalf("profile name not shown escaped\n%q", view)
	}
}
