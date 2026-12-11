package api

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
)

// Core #2133 binds a queue plan to the exact page (service and filter) the draft
// was read from, so the pre-dispatch check must re-read that page, not a default.
func TestOperatorQueuePlanPrecheckReadsTheDraftPage(t *testing.T) {
	plan := "queue-plan-service-restart-0123456789abcdef0123456789abcdef"
	row := OperatorQueueRow{RowID: "row", ServiceID: "root", Kind: "failed_check", Status: "open", Severity: "warning",
		CreatedAt: "2026-12-11T00:00:00.000Z", Summary: "planned", PlanID: &plan}
	preview := OperatorPreview{ServiceID: "root", ActionID: "queue_plan_execute", DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch"}
	ready := OperatorAvailability{Supported: true, Available: true}
	detail := OperatorDetail{Summary: OperatorService{ServiceID: "root", DisplayName: "Original", DefinitionRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Installed: "yes", Configured: "yes", Running: "yes", HealthStatus: "unknown", UpdateStatus: "not_checked", CapabilityIDs: []string{}}, Provider: OperatorProvider{Role: "service", Availability: ready}, Dependencies: []OperatorEdge{}, Endpoints: []OperatorEndpoint{}, VariableMetadata: []OperatorVariable{}, SetupMetadata: []OperatorSetupStep{}, ActionMetadata: []OperatorAction{}}
	if !detail.Valid() {
		t.Fatal("detail fixture violates selected contract")
	}
	for name, tc := range map[string]struct {
		service, filter, wantService, wantFilter, revision string
		mutate                                            func(*OperatorQueueRow)
		ok                                                bool
	}{
		"global all":      {"", "all", "", "all", "revision", nil, true},
		"service default": {"root", "", "root", "open", "revision", nil, true},
		"revision moved":  {"", "all", "", "all", "other", nil, false},
		"foreign service": {"other", "all", "other", "all", "revision", nil, false},
		"plan changed":    {"", "all", "", "all", "revision", func(r *OperatorQueueRow) { other := plan + "x"; r.PlanID = &other }, false},
		"no longer open":  {"", "all", "", "all", "revision", func(r *OperatorQueueRow) { r.Status = "acknowledged" }, false},
	} {
		t.Run(name, func(t *testing.T) {
			reads := 0
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Path == "/api/operator/v2/services/root" {
					json.NewEncoder(w).Encode(OperatorEnvelope[OperatorDetail]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: detail})
					return
				}
				if r.URL.Path != "/api/operator/v2/queue" || r.URL.Query().Get("serviceId") != tc.wantService || r.URL.Query().Get("status") != tc.wantFilter {
					t.Errorf("queue read retargeted: %s", r.URL.String())
					w.WriteHeader(400)
					return
				}
				reads++
				current := row
				if tc.mutate != nil {
					tc.mutate(&current)
				}
				page := OperatorPage[OperatorQueueRow]{SnapshotID: "snapshot", SourceRevision: tc.revision, Rows: []OperatorQueueRow{current}, ExpiresAt: "2099-10-08T00:00:00.000Z"}
				json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[OperatorQueueRow]]{ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: "2026-12-11T00:00:00.000Z", Data: page})
			}))
			defer server.Close()
			client, err := NewClient(server.URL, server.Client(), "")
			if err != nil {
				t.Fatal(err)
			}
			source := OperatorExecutionSource{QueueRow: &row, QueueService: tc.service, QueueFilter: tc.filter}
			err = client.operatorExecutionAvailable(context.Background(), preview, source, &operatorExecutionObservation{})
			if tc.ok != (err == nil) {
				t.Fatalf("precheck = %v", err)
			}
			var public *OperatorPublicError
			if !tc.ok && tc.service != "other" && (!errors.As(err, &public) || public.Code != "binding_stale") {
				t.Fatalf("changed page was not stale: %v", err)
			}
			if tc.service == "other" && reads != 0 {
				t.Fatal("foreign draft service was read")
			}
		})
	}
}
