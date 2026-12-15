package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestAction269PrefetchIsReadOnlyBoundedAndFenced(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.service = ""
	m.acceptPageSelection(m.ticket())
	ready := api.OperatorAvailability{Supported: true, Available: true}
	m.discovery.Capabilities = []api.OperatorCapability{{ID: "service_start", Availability: ready}}
	now := time.Now()
	m.observationClock = func() time.Time { return now }
	lifecycle := operatorReloadLifecycleFixture()
	lifecycle.Generation = &m.services.Rows[0].Generation
	reads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		reads++
		if r.Method != "GET" {
			t.Error("prefetch dispatched a write")
		}
		if strings.HasSuffix(r.URL.Path, "reconciliation-context") {
			json.NewEncoder(w).Encode(struct {
				ContractVersion string              `json:"contractVersion"`
				Context         api.OperatorContext `json:"context"`
			}{"service-lasso-durable-reconciliation-context.v1", m.binding})
			return
		}
		if strings.HasSuffix(r.URL.Path, "lifecycle-availability") {
			json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorLifecycleAvailability]{ContractVersion: api.OperatorContract, RequestID: "read", GeneratedAt: "2026-12-15T00:00:00.000Z", Data: lifecycle})
			return
		}
		configHistoryError(w, 404, "not_found")
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "fixture-token")
	if err != nil {
		t.Fatal(err)
	}
	m.client = client
	command := m.prefetchServiceActions()
	if command == nil || m.prefetchServiceActions() != nil {
		t.Fatal("prefetch not single flight")
	}
	result := command().(operatorActionAvailability)
	if result.Err != nil {
		t.Fatal(result.Err)
	}
	m.acceptActionAvailability(result)
	if reads != 4 || m.actionAvailability == nil || m.actionAvailability.Lifecycle.ServiceID != "demo-api" || m.prefetchServiceActions() != nil {
		t.Fatal("prefetch did not retain bounded current availability")
	}
	m, command = shortcutKey(m, "S")
	if command != nil || m.loading || m.navigationLevel() != 2 || m.row != 2 {
		t.Fatal("fresh prefetched availability did not populate adjacent action instantly")
	}
	if m.actionAvailability.Ticket.Binding != m.binding {
		t.Fatal("wrong actor receipt")
	}
	changed := m
	changed.binding = selectedOperatorTestContext("b")
	if changed.cachedServiceActions("demo-api", *lifecycle.Generation) != nil {
		t.Fatal("prefetch crossed actor context")
	}
	now = now.Add(3 * time.Second)
	if m.cachedServiceActions("demo-api", *lifecycle.Generation) != nil {
		t.Fatal("expired prefetch authorized action")
	}
}
func TestAction269PrefetchLateSelectionCannotOpenTask(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.service = ""
	m.actionAvailabilitySequence = 1
	m.actionAvailabilityPending = true
	original := operatorActionAvailability{Ticket: m.ticket(), Service: m.services.Rows[0].ServiceID, Generation: m.services.Rows[0].Generation, Sequence: 1, Lifecycle: operatorReloadLifecycleFixture()}
	m.row = 1
	m.acceptActionAvailability(original)
	if m.actionAvailability != nil || m.draft.Dirty || m.serviceShortcutAction != "" {
		t.Fatal("late focused-service observation opened or populated another service")
	}
}
func TestAction269CombinedActionsKeepOriginalGuardedDraft(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey = "lifecycle"
	m.lifecycle = pointerLifecycle269()
	m.acceptPageSelection(m.ticket())
	revision := "declared-revision"
	m.actions = &api.OperatorActionForm{ServiceID: m.service, DefinitionRevision: "definition", Availability: api.OperatorAvailability{Supported: true, Available: true}, Actions: []api.OperatorAction{{ActionID: "ping", ExpectedRevision: &revision, Availability: api.OperatorAvailability{Supported: true, Available: true}}}}
	m.row = m.declaredActionOffset()
	if !m.canStartDraft() {
		t.Fatal("combined declared action not eligible")
	}
	m.beginEdit()
	if !m.draft.Dirty || m.draft.Action != "declared_action_run" || m.draft.DeclaredID != "ping" || m.draft.Expected != revision || m.draft.ReadJourney != "lifecycle" || !m.draftSelectionCurrent() {
		t.Fatal("combined Actions changed declared action binding")
	}
}
