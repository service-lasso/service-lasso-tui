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

func TestQueueTimestampTransportNULKeepsQuoteAndSingleReviewedDispatch(t *testing.T) {
	for _, shape := range []string{"control-null", "rune-null", "prefixed-colon"} {
		t.Run(shape, func(t *testing.T) {
			const timestamp = "2026-12-13T16:36:22.000Z"
			binding := selectedOperatorTestContext("a")
			_, discovery, _ := terminalRefreshFixture(t)
			discovery.Capabilities[0] = api.OperatorCapability{ID: "queue_defer", Availability: api.OperatorAvailability{Supported: true, Available: true}, RequiredProfile: "operator", RequiredScopes: []string{"service-lasso:read", "service-lasso:config:write"}, ConfirmationPolicy: "none", BindingRequirements: []string{"projection_revision"}}
			discovery.Capabilities = append(discovery.Capabilities, api.OperatorCapability{ID: "read_queue", Availability: api.OperatorAvailability{Supported: true, Available: true}, RequiredProfile: "observer", RequiredScopes: []string{"service-lasso:read"}, ConfirmationPolicy: "none", BindingRequirements: []string{}})
			if !discovery.Valid() {
				t.Fatal("invalid discovery fixture")
			}
			row := api.OperatorQueueRow{RowID: "original-row", ServiceID: "root", Kind: "manual", Status: "open", Severity: "info", CreatedAt: "2026-10-08T00:00:00.000Z", Summary: "original"}
			var posts atomic.Int32
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				switch r.URL.Path {
				case "/api/operator/v2/reconciliation-context":
					json.NewEncoder(w).Encode(struct {
						ContractVersion string              `json:"contractVersion"`
						Context         api.OperatorContext `json:"context"`
					}{"service-lasso-durable-reconciliation-context.v1", binding})
				case "/api/operator/v2/discovery":
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDiscovery]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: discovery})
				case "/api/operator/v2/queue":
					if r.Method != "GET" || r.URL.Query().Get("serviceId") != "root" || r.URL.Query().Get("status") != "all" {
						t.Error("wrong bound queue read")
						w.WriteHeader(400)
						return
					}
					current, revision := row, "revision"
					if posts.Load() > 0 {
						current.Status = "deferred"
						revision = "revision-after"
					}
					page := api.OperatorPage[api.OperatorQueueRow]{SnapshotID: "snapshot", SourceRevision: revision, Rows: []api.OperatorQueueRow{current}, ExpiresAt: "2099-10-08T00:00:00.000Z"}
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorQueueRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: page})
				case "/api/operator/v2/queue/original-row/defer":
					var body struct {
						ExpectedRevision string `json:"expectedRevision"`
						DeferredUntil    string `json:"deferredUntil"`
					}
					if r.Method != "POST" || json.NewDecoder(r.Body).Decode(&body) != nil || body.ExpectedRevision != "revision" || body.DeferredUntil != timestamp {
						t.Error("timestamp or revision changed")
						w.WriteHeader(400)
						return
					}
					posts.Add(1)
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorQueueMutation]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: api.OperatorQueueMutation{RowID: row.RowID, SourceRevision: "revision-after", Status: "deferred"}})
				default:
					t.Error("unexpected request")
					w.WriteHeader(400)
				}
			}))
			defer server.Close()
			client, err := api.NewClient(server.URL, server.Client(), "source-token")
			if err != nil {
				t.Fatal(err)
			}
			m := operatorModel{ctx: context.Background(), client: client, epoch: 1, journey: "queue", service: "root", focus: 1, binding: binding, discovery: &discovery, width: 120, height: 32, queue: operatorPageState[api.OperatorQueueRow]{Revision: "revision", Expiry: "2099-10-08T00:00:00.000Z", Rows: []api.OperatorQueueRow{row}}}
			m.acceptPageSelection(m.ticket())
			m.beginEdit()
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q"), Alt: true})
			parts := strings.Split(timestamp, ":")
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: append([]rune{0}, []rune(parts[0])...)})
			for _, part := range parts[1:] {
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyCtrlV})
				switch shape {
				case "control-null":
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyNull})
				case "rune-null":
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{0}})
				}
				if !m.navigationLiteralNext {
					t.Fatal("transport NUL consumed quote arm")
				}
				colon := []rune{':'}
				if shape == "prefixed-colon" {
					colon = []rune{0, ':'}
				}
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: colon})
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: append([]rune{0}, []rune(part)...)})
			}
			if m.draft.Text != timestamp || m.palette != nil || !strings.Contains(m.View(), timestamp+"▏") {
				t.Fatal("complete visible timestamp changed")
			}
			next, command := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if command != nil || !m.draft.Review || posts.Load() != 0 {
				t.Fatal("first Enter bypassed review")
			}
			next, command = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if command == nil || posts.Load() != 0 {
				t.Fatal("review did not create one dispatch")
			}
			repeated, again := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = repeated.(operatorModel)
			if again != nil {
				t.Fatal("sent task replayed")
			}
			reply := command().(operatorDirectResult)
			if reply.Err != nil || !reply.Dispatched || posts.Load() != 1 {
				t.Fatalf("defer failed: %v posts=%d", reply.Err, posts.Load())
			}
			next, refresh := m.Update(reply)
			m = next.(operatorModel)
			if refresh == nil {
				t.Fatal("missing fresh readback")
			}
			next, _ = m.Update(refresh())
			m = next.(operatorModel)
			if posts.Load() != 1 || len(m.queue.Rows) != 1 || m.queue.Rows[0].Status != "deferred" {
				t.Fatal("deferred readback lost or replayed")
			}
		})
	}
}

func TestTimestampNULFilteringPreservesOtherEditorsPasteAndGlobals(t *testing.T) {
	timestamp := operatorModel{draft: operatorDraft{Action: "queue_defer", Dirty: true}}
	unquoted := navigationKey243(timestamp, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{0, ':'}})
	if unquoted.palette != nil || unquoted.draft.Text != ":" {
		t.Fatal("unquoted colon escaped timestamp field")
	}
	pasted := navigationKey243(timestamp, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{0, ':'}, Paste: true})
	if pasted.draft.Text != "\x00:" {
		t.Fatal("paste data was normalized")
	}
	schema := &api.OperatorPayloadSchema{Types: []string{"string"}, Properties: []api.OperatorPayloadProperty{}, Required: []string{}}
	payload := operatorModel{draft: operatorDraft{Action: "declared_action_run", Dirty: true, Payload: newOperatorPayloadNode(schema, true), InlinePayload: true}}
	payload.editKey(tea.KeyMsg{Type: tea.KeyCtrlV})
	if !payload.draft.LiteralNext {
		t.Fatal("payload quote not armed")
	}
	payload = navigationKey243(payload, tea.KeyMsg{Type: tea.KeyNull})
	if payload.draft.Text != "\x00" {
		t.Fatal("legitimate quoted payload NUL removed")
	}
}

func TestQueuePlanConfirmationQuotesQAndIgnoresOnlyTransportNUL(t *testing.T) {
	for _, shape := range []string{"control-null", "rune-null", "prefixed-q"} {
		t.Run(shape, func(t *testing.T) {
			m := confirmationSpaceModel(t)
			phrase := "confirm queue-plan-execute " + strings.Repeat("a", 32)
			m.journey = "queue"
			m.focus = 1
			m.width = 120
			m.height = 32
			m.draft.Action = "queue_plan_execute"
			m.draft.ReadJourney = "queue"
			m.draft.ReadFilter = "all"
			m.draft.Expected = "revision"
			m.draft.Preview.ActionID = "queue_plan_execute"
			m.draft.Preview.Confirmation.PhraseKey = &phrase
			plan := "plan"
			row := api.OperatorQueueRow{RowID: "original-row", ServiceID: "root", Kind: "manual", Status: "open", Severity: "info", CreatedAt: "2026-10-08T00:00:00.000Z", Summary: "original", PlanID: &plan}
			m.draft.QueueRow = &row
			m.acceptPageSelection(m.ticket())
			operation, _, detail := terminalRefreshFixture(t)
			operation.ActionID = "queue_plan_execute"
			operation.Status = "running"
			operation.Phase = "executing"
			operation.Outcome = nil
			if !operation.Valid() {
				t.Fatal("invalid operation fixture")
			}
			binding := m.binding
			var posts atomic.Int32
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				switch r.URL.Path {
				case "/api/operator/v2/reconciliation-context":
					json.NewEncoder(w).Encode(struct {
						ContractVersion string              `json:"contractVersion"`
						Context         api.OperatorContext `json:"context"`
					}{"service-lasso-durable-reconciliation-context.v1", binding})
				case "/api/operator/v2/services/root":
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorDetail]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: detail})
				case "/api/operator/v2/queue":
					if r.URL.Query().Get("serviceId") != "root" || r.URL.Query().Get("status") != "all" {
						t.Error("wrong original queue scope")
						w.WriteHeader(400)
						return
					}
					page := api.OperatorPage[api.OperatorQueueRow]{SnapshotID: "snapshot", SourceRevision: "revision", Rows: []api.OperatorQueueRow{row}, ExpiresAt: "2099-10-08T00:00:00.000Z"}
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorQueueRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: page})
				case "/api/operator/v2/services/root/execute":
					var body api.OperatorExecuteRequest
					if r.Method != "POST" || json.NewDecoder(r.Body).Decode(&body) != nil || body.ConfirmationResponse == nil || *body.ConfirmationResponse != phrase || body.PlanID != "plan" || body.ExpectedRevision != "revision" {
						t.Error("original exact confirmation changed")
						w.WriteHeader(400)
						return
					}
					posts.Add(1)
					w.WriteHeader(202)
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorSubmission]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: api.OperatorSubmission{Kind: "accepted", Operation: operation}})
				default:
					t.Error("unexpected request")
					w.WriteHeader(400)
				}
			}))
			defer server.Close()
			client, err := api.NewClient(server.URL, server.Client(), "source-token")
			if err != nil {
				t.Fatal(err)
			}
			m.client = client
			m.ctx = context.Background()
			for _, r := range phrase {
				if r == 'q' {
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyCtrlV})
					if shape == "control-null" {
						m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyNull})
					}
					if shape == "rune-null" {
						m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{0}})
					}
					if !m.navigationLiteralNext {
						t.Fatal("modifier NUL consumed literal q arm")
					}
				}
				runes := []rune{r}
				if r == 'q' && shape == "prefixed-q" {
					runes = []rune{0, r}
				}
				next, command := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: runes})
				m = next.(operatorModel)
				if command != nil || posts.Load() != 0 || m.draft.Sent {
					t.Fatal("phrase typing quit or dispatched")
				}
			}
			if m.draft.Text != phrase || !strings.Contains(m.View(), phrase+"▏") {
				t.Fatal("complete expected phrase not visible")
			}
			next, command := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if command == nil || posts.Load() != 0 || !m.draft.Sent {
				t.Fatal("exact reviewed phrase did not create a dispatch")
			}
			_, again := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			if again != nil {
				t.Fatal("sent confirmation replayed")
			}
			result := command().(operatorSubmitted)
			if result.Err != nil || posts.Load() != 1 || result.Submission.Operation.OperationID != operation.OperationID {
				t.Fatalf("one exact execute failed: %v count=%d", result.Err, posts.Load())
			}
		})
	}
}

func TestQueuePlanLiteralScopeKeepsUnarmedQTextAndPrePreviewData(t *testing.T) {
	m := confirmationSpaceModel(t)
	m.draft.Action = "queue_plan_execute"
	m.draft.Preview.ActionID = "queue_plan_execute"
	next, quit := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	if quit != nil || next.(operatorModel).draft.Text != "q" {
		t.Fatal("unquoted q escaped confirmation field")
	}
	m.draft.Preview = nil
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{0}})
	if m.draft.Text != "\x00" {
		t.Fatal("pre-preview data was normalized")
	}
}
