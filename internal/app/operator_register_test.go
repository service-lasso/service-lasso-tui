package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const registerAppRepo = "service-lasso/lasso-node"
const registerAppTarget = "register-service"

func registerAppAvailability(available bool) api.OperatorRegisterAvailability {
	availability := api.OperatorAvailability{Supported: true, Available: available}
	if !available {
		reason := "permission_denied"
		availability.ReasonCode = &reason
	}
	return api.OperatorRegisterAvailability{
		Availability:     availability,
		ExpectedRevision: "register-revision",
		Allowlist: []api.OperatorRegisterAllowlistEntry{
			{Repo: registerAppRepo}, {Repo: "service-lasso/lasso-python"},
		},
	}
}

func registerAppPreview() api.OperatorRegisterPreview {
	soon := time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z")
	id := "confirmation"
	phrase := "confirm service-install " + strings.Repeat("a", 32)
	return api.OperatorRegisterPreview{
		PlanID: "register-plan", ExpectedRevision: "register-revision",
		Selection: api.OperatorRegisterSelection{
			Repo: registerAppRepo, Tag: "v1.0.0", ExpectedCommit: strings.Repeat("b", 40),
			ExpectedManifestSha256: strings.Repeat("a", 64), TargetServiceID: registerAppTarget,
		},
		Confirmation: api.OperatorRegisterConfirmation{Required: true, ID: &id, PhraseKey: &phrase},
		ExpiresAt:    soon,
	}
}

func registerAppOperation() api.OperatorOperation {
	now := time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	soon := time.Now().Add(time.Hour).UTC().Format("2006-01-02T15:04:05.000Z")
	return api.OperatorOperation{OperationID: "sro_" + strings.Repeat("a", 32), ActionID: "service_registration",
		ServiceID: registerAppTarget, Targets: []string{registerAppTarget}, Status: "running", Phase: "executing",
		CorrelationID: "service-registration-operation", CreatedAt: now, UpdatedAt: now, ExpiresAt: soon}
}

func registerAppModel(t *testing.T, handler http.HandlerFunc, available bool) operatorModel {
	t.Helper()
	server := httptest.NewServer(handler)
	t.Cleanup(server.Close)
	client, err := api.NewClient(server.URL, server.Client(), "token")
	if err != nil {
		t.Fatal(err)
	}
	_, discovery, _ := terminalRefreshFixture(t)
	binding := selectedOperatorTestContext("a")
	availability := registerAppAvailability(available)
	model := operatorModel{
		ctx: context.Background(), client: client, discovery: &discovery, journey: "register",
		focus: 1, row: 0, epoch: 1, request: 1, binding: binding, width: 120, height: 40,
		register: &availability,
	}
	model.acceptPageSelection(model.ticket())
	return model
}

func registerAppHandler(t *testing.T, binding api.OperatorContext, available, executeError bool, executes *atomic.Int32) http.HandlerFunc {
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
		case "/api/operator/v2/register/availability":
			encode(registerAppAvailability(available))
		case "/api/operator/v2/register/preview":
			encode(registerAppPreview())
		case "/api/operator/v2/register/execute":
			executes.Add(1)
			if executeError {
				w.WriteHeader(http.StatusConflict)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request","generatedAt":"2026-12-07T00:00:00.000Z","error":{"code":"binding_stale","messageKey":"operator.error.binding_stale","retryability":"new_preview","fieldErrors":[]}}`))
				return
			}
			encode(api.OperatorSubmission{Kind: "accepted", Operation: registerAppOperation()})
		case "/api/operator/v2/installed":
			encode(api.OperatorPage[api.OperatorInstalledRow]{SnapshotID: "snapshot", SourceRevision: "revision",
				ExpiresAt: time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z"),
				Rows: []api.OperatorInstalledRow{{RowID: registerAppTarget, ServiceID: registerAppTarget,
					Name: "Register service", Role: "service", Installed: true, Configured: false, Running: false}}})
		case "/api/operator/v2/services":
			encode(api.OperatorPage[api.OperatorService]{SnapshotID: "snapshot", SourceRevision: "revision",
				ExpiresAt: time.Now().Add(time.Minute).UTC().Format("2006-01-02T15:04:05.000Z"),
				Rows: []api.OperatorService{{ServiceID: registerAppTarget, DisplayName: "Register service",
					Description: "", DefinitionRevision: "definition", Generation: "generation", ModelEpoch: "epoch",
					Installed: "yes", Configured: "no", Running: "no", HealthStatus: "unknown",
					UpdateStatus: "not_checked", CapabilityIDs: []string{}}}})
		case "/api/operator/v2/operations/" + registerAppOperation().OperationID:
			settled := registerAppOperation()
			outcome := "succeeded"
			settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
			encode(api.OperatorReadback{Operation: settled})
		case "/api/operator/v2/services/" + registerAppTarget:
			w.WriteHeader(http.StatusNotFound)
		default:
			t.Errorf("unexpected registration flow request %s", r.URL.Path)
			http.NotFound(w, r)
		}
	}
}

func prepareRegister(t *testing.T, model *operatorModel) {
	t.Helper()
	if command := model.beginRegister(); command != nil {
		t.Fatal("opening the registration form dispatched a request")
	}
	if model.registerForm == nil {
		t.Fatal("registration form did not open")
	}
	model.registerForm.Tag = "v1.0.0"
	model.registerForm.Commit = strings.Repeat("b", 40)
	model.registerForm.SHA256 = strings.Repeat("a", 64)
	command := model.previewRegister()
	if command == nil {
		t.Fatal("registration preview did not start")
	}
	updated, _ := model.Update(command())
	*model = updated.(operatorModel)
	if model.registerForm == nil || model.registerForm.Preview == nil {
		t.Fatalf("registration preview was not retained: %+v", model.registerForm)
	}
}

func TestOperatorRegisterFormValidationMessages(t *testing.T) {
	availability := registerAppAvailability(true)
	form := &operatorRegisterForm{Repo: registerAppRepo, Tag: "v1.0.0", Commit: strings.Repeat("b", 40),
		SHA256: strings.Repeat("a", 64), Availability: availability}
	if message := operatorRegisterFormValid(form); message != "" {
		t.Fatalf("valid form rejected: %s", message)
	}
	cases := []struct {
		name string
		edit func(*operatorRegisterForm)
		want string
	}{
		{"unapproved repository", func(f *operatorRegisterForm) { f.Repo = "service-lasso/not-approved" }, "approved"},
		{"malformed tag", func(f *operatorRegisterForm) { f.Tag = "bad tag" }, "Tag"},
		{"short commit", func(f *operatorRegisterForm) { f.Commit = "short" }, "40-character"},
		{"uppercase sha", func(f *operatorRegisterForm) { f.SHA256 = strings.ToUpper(strings.Repeat("a", 64)) }, "SHA-256"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			candidate := *form
			tc.edit(&candidate)
			if message := operatorRegisterFormValid(&candidate); !strings.Contains(message, tc.want) {
				t.Fatalf("validation message %q does not contain %q", message, tc.want)
			}
		})
	}
}

func TestOperatorRegisterRowsShowAvailabilityAndAllowlist(t *testing.T) {
	availability := registerAppAvailability(true)
	rows := strings.Join(operatorRegisterRows(&availability, false, false), "\n")
	if !strings.Contains(rows, registerAppRepo) || !strings.Contains(rows, "service-lasso/lasso-python") {
		t.Fatalf("allowlist rows missing: %s", rows)
	}
	unsupported := strings.Join(operatorRegisterRows(nil, true, false), "\n")
	if !strings.Contains(unsupported, "Core does not support registration") {
		t.Fatalf("unsupported row missing: %s", unsupported)
	}
}

func TestOperatorRegisterDeclineSendsNoExecute(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := registerAppModel(t, registerAppHandler(t, binding, true, false, &executes), true)
	prepareRegister(t, &model)
	view := model.View()
	for _, want := range []string{"Target service: " + registerAppTarget, "Expected commit: " + strings.Repeat("b", 40),
		"Manifest SHA-256: " + strings.Repeat("a", 64)} {
		if !strings.Contains(view, want) {
			t.Fatalf("registration preview missing %q\n%s", want, view)
		}
	}
	updated, _ := model.Update(tea.KeyMsg{Type: tea.KeyEsc})
	model = updated.(operatorModel)
	if model.registerForm != nil || executes.Load() != 0 {
		t.Fatal("declining the registration preview executed")
	}
}

func TestOperatorRegisterWrongPhraseRefusesThenExecutesOnce(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := registerAppModel(t, registerAppHandler(t, binding, true, false, &executes), true)
	prepareRegister(t, &model)
	phrase := *model.registerForm.Preview.Confirmation.PhraseKey
	model.registerForm.Text = phrase[:len(phrase)-1] + "z"
	if command := model.submitRegister(); command != nil || executes.Load() != 0 {
		t.Fatal("incorrect registration phrase dispatched an execute")
	}
	model.registerForm.Text = phrase
	updated, command := model.Update(tea.KeyMsg{Type: tea.KeyEnter})
	model = updated.(operatorModel)
	if command == nil || !model.registerForm.Sent || executes.Load() != 0 {
		t.Fatal("confirmed registration preview did not dispatch")
	}
	updated, next := model.Update(command())
	model = updated.(operatorModel)
	if executes.Load() != 1 || model.operation == nil || model.operation.Operation.OperationID != registerAppOperation().OperationID ||
		model.registerForm != nil || model.registerOperationID != registerAppOperation().OperationID || next == nil {
		t.Fatalf("registration execute did not retain the exact operation: %+v", model.operation)
	}
	outcome := "succeeded"
	settled := registerAppOperation()
	settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
	model.pollInFlight = true
	model.pollRequest++
	updated, pollCommand := model.Update(operatorPoll{Epoch: 1, Sequence: model.pollRequest, ID: settled.OperationID,
		Binding: binding, Readback: api.OperatorReadback{Operation: settled}})
	model = updated.(operatorModel)
	if model.registerOperationID != "" || pollCommand == nil || model.operation == nil ||
		model.operation.Operation.Status != "succeeded" {
		t.Fatal("settled registration operation did not clear its refresh marker")
	}
	reload := model.reloadRegister()
	if reload == nil {
		t.Fatal("registration refresh was not available after settlement")
	}
	updated, _ = model.Update(reload())
	model = updated.(operatorModel)
	if model.register == nil || len(model.installed.Rows) != 1 || !model.installed.Rows[0].Installed ||
		len(model.services.Rows) != 1 || model.services.Rows[0].ServiceID != registerAppTarget {
		t.Fatal("registration refresh did not update availability, Installed and Services")
	}
}

func TestOperatorRegisterUnavailableSendsNoExecute(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	model := registerAppModel(t, registerAppHandler(t, binding, false, false, &executes), false)
	if command := model.beginRegister(); command != nil || model.registerForm != nil {
		t.Fatal("unavailable registration opened a form")
	}
	if !strings.Contains(model.View(), "Registration is unavailable: permission denied") || executes.Load() != 0 {
		t.Fatal("unavailable registration was not shown distinctly")
	}
}

func TestOperatorRegisterReadFailureReportsUnsupportedCore(t *testing.T) {
	m := dashboardTestModel()
	m.journey = "register"
	if !m.adminReadFailed(&api.OperatorPublicError{Code: "not_found"}) {
		t.Fatal("registration read failure was not classified as an admin read failure")
	}
	if !strings.Contains(m.View(), "Core does not support registration.") {
		t.Fatalf("unsupported registration row missing\n%s", m.View())
	}
}

// A registration operation must be storable and decodable as a saved record,
// otherwise tracking it and clearing it after settlement would fail.
func TestRegistrationOperationRoundTripsSavedRecord(t *testing.T) {
	operation := registerAppOperation()
	binding := selectedOperatorTestContext("a")
	raw, err := savedV3Bytes(api.OperatorSavedV3{Version: 3, OperationID: operation.OperationID,
		ServiceID: operation.ServiceID, Scope: operation.Scope, ActionID: operation.ActionID, Context: binding})
	if err != nil {
		t.Fatal(err)
	}
	if record, err := api.DecodeOperatorSavedV3(raw); err != nil || record.ActionID != "service_registration" {
		t.Fatalf("registration record did not round trip: %v", err)
	}
}
