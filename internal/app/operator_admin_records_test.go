package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func admin277Fixture(journey, state string, w, h int) operatorModel {
	m := sharedScreenFixture(journey, state, w, h)
	m.security.Rows = []api.OperatorSecurityRow{{RowID: "runtime-policy", Policy: &api.OperatorSecurityPolicy{RemoteAuthRequired: true}}, {RowID: "current-actor", Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read"}}}}
	m.network = operatorPageState[api.OperatorNetworkRow]{Snapshot: "snapshot", Expiry: "2100-01-01T00:00:00.000Z", Complete: true, Rows: []api.OperatorNetworkRow{{RowID: "endpoint", ServiceID: "demo-api", EndpointID: "http", Label: "HTTP", Exposure: "local", Allocated: true}}}
	m.routes.Rows = []api.OperatorRoutesRow{{RowID: "route", ServiceID: "demo-api", EndpointID: "http", Provider: "traefik", State: "intent", IntentOnly: true}}
	m.installed = operatorPageState[api.OperatorInstalledRow]{Snapshot: "snapshot", Expiry: "2100-01-01T00:00:00.000Z", Complete: true, Rows: []api.OperatorInstalledRow{{RowID: "package", ServiceID: "demo-api", Name: "Demo API", Installed: true, DeclaredVersion: ptrScreen("1.2.3")}}}
	m.mcp = operatorPageState[api.OperatorMcpRow]{Snapshot: "snapshot", Expiry: "2100-01-01T00:00:00.000Z", Complete: true, Rows: []api.OperatorMcpRow{{RowID: "mcp", Status: &api.OperatorMcpStatus{Mode: "read-only", Enabled: true}}}}
	m.telemetry = operatorPageState[api.OperatorTelemetryRow]{Snapshot: "snapshot", Expiry: "2100-01-01T00:00:00.000Z", Complete: true, Rows: []api.OperatorTelemetryRow{{RowID: "summary", Summary: &api.OperatorTelemetrySummary{RetainedCount: 10, Capacity: 256}}}}
	uptime := int64(120000)
	m.adminRuntimeReceipt = m.observationTime()
	m.adminRuntime = &api.OperatorStackRuntimeFrame{ObservedAt: "2026-12-15T10:00:00.000Z", CoreUptimeMS: &uptime}
	if state == "empty" || state == "loading" || state == "error" {
		m.security.Rows = nil
		m.network.Rows = nil
		m.routes.Rows = nil
		m.installed.Rows = nil
		m.mcp.Rows = nil
		m.telemetry.Rows = nil
		m.adminRuntime = nil
	}
	return m
}
func TestAdmin277TablesAndDetailsGoldens(t *testing.T) {
	withForcedColor(t, false)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		for _, journey := range []string{"runtime", "network", "routes", "admin_variables", "mcp", "security", "telemetry", "installed"} {
			for _, state := range []string{"loading", "empty", "error", "success"} {
				t.Run(fmt.Sprintf("%s-%s-%dx%d", journey, state, size[0], size[1]), func(t *testing.T) {
					m := admin277Fixture(journey, state, size[0], size[1])
					view := m.View()
					assertScreenBounds(t, view, size[0], size[1])
					teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(view))
					if state == "success" && journey != "admin_variables" {
						records, _ := m.adminRecords()
						if len(records) != len(m.rowLines()) {
							t.Fatal("DTO identity expanded into display rows")
						}
						m.openNavigationItem()
						if m.navigationLevel() != 2 || m.navigationItemID != records[0].ID {
							t.Fatal("stable L2 descent missing")
						}
						detail := m.View()
						assertScreenBounds(t, detail, size[0], size[1])
						t.Run("detail", func(t *testing.T) { teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(detail)) })
						if !strings.Contains(detail, records[0].Subject) {
							t.Fatal("selected record detail absent")
						}
					}
				})
			}
		}
	}
}
func TestAdmin277StableDetailAndScope(t *testing.T) {
	m := admin277Fixture("security", "success", 80, 24)
	m.row = 1
	m.openNavigationItem()
	m.security.Rows[0], m.security.Rows[1] = m.security.Rows[1], m.security.Rows[0]
	detail, _ := m.adminItemDetail()
	if !strings.Contains(strings.Join(detail, " "), "Effective grants") {
		t.Fatal("L2 followed index instead of RowID")
	}
	m.binding.ActorBinding = "different"
	if detail, _ := m.adminItemDetail(); strings.Contains(strings.Join(detail, " "), "Effective grants") {
		t.Fatal("foreign actor retained detail")
	}
	m = admin277Fixture("admin_variables", "success", 80, 24)
	m.variables.Rows = []api.OperatorVariable{{Name: "PRIVATE_SENTINEL", Scope: "global", Resolution: "masked"}}
	if len(m.rowLines()) != 0 || strings.Contains(m.View(), "PRIVATE_SENTINEL") {
		t.Fatal("service inventory became global")
	}
}
func TestActivity277ScopesAndIntegrity(t *testing.T) {
	m := sharedScreenFixture("inbox", "success", 120, 36)
	m.inbox.Rows = append(m.inbox.Rows, api.OperatorInboxRow{Status: "read", Visibility: "visible"})
	summary := m.activitySummary()
	if !strings.Contains(summary, "unread 1 · visible 2 · hidden 0") || !strings.Contains(summary, "hidden total unknown") {
		t.Fatal(summary)
	}
	m.inbox.Complete = false
	if !strings.Contains(m.activitySummary(), "partial filter") {
		t.Fatal("partial counted as complete")
	}
	m.inbox.Complete = true
	m.inbox.Stale = true
	if !strings.Contains(m.activitySummary(), "retained filter") {
		t.Fatal("stale counted as current")
	}
	m = sharedScreenFixture("audit", "success", 120, 36)
	m.audit.Rows = append(m.audit.Rows, api.OperatorAuditRow{RowID: "fanout-target", Integrity: "failed"})
	summary = m.activitySummary()
	if !strings.Contains(summary, "mixed") || !strings.Contains(summary, "2 projected rows") || !strings.Contains(summary, "Durable count unknown") || !strings.Contains(summary, "whole chain not reported") {
		t.Fatal(summary)
	}
	m.journey = "queue"
	m.acceptPageSelection(m.ticket())
	plan := "update_check"
	m.queue.Rows[0].PlanID = &plan
	if !strings.Contains(strings.Join(m.rowLines(), " "), "▶ plan available") {
		t.Fatal("admitted plan missing")
	}
	m.queue.Rows[0].PlanID = nil
	if strings.Contains(strings.Join(m.rowLines(), " "), "plan available") {
		t.Fatal("invented plan")
	}
}

func TestAdmin277ListAndDetailFenceForeignSources(t *testing.T) {
	for _, journey := range []string{"runtime", "security", "mcp", "network", "routes", "installed", "telemetry"} {
		for _, kind := range []string{"actor", "epoch", "permission", "failed-form"} {
			t.Run(journey+"/"+kind, func(t *testing.T) {
				m := admin277Fixture(journey, "success", 80, 24)
				m.openNavigationItem()
				original, _ := m.adminItemDetail()
				needle := strings.Join(original, " ")
				if needle == "" {
					t.Fatal("fixture has no admitted detail")
				}
				switch kind {
				case "actor":
					m.binding.ActorBinding = "foreign"
				case "epoch":
					m.epoch++
				case "permission":
					m.observations = map[observationScope]observationPoll{m.observationScope(): {Failures: 1, RetentionAllowed: false}}
				case "failed-form":
					m.failedFormSelections = map[string]operatorPageSelection{m.journey: m.pageSelection()}
				}
				if len(m.rowLines()) != 0 {
					t.Fatal("foreign or revoked list still selectable")
				}
				detail, _ := m.adminItemDetail()
				if len(detail) != 1 || detail[0] != "Selected metadata unavailable; refresh the current scoped read." {
					t.Fatal("foreign or revoked detail still visible")
				}
			})
		}
	}
}
func TestAdmin277RuntimeReceiptBecomesExplicitlyRetained(t *testing.T) {
	m := admin277Fixture("runtime", "success", 80, 24)
	received := m.adminRuntimeReceipt
	m.observationClock = func() time.Time { return received.Add(10 * time.Minute) }
	if !strings.Contains(m.adminSnapshotStatus(), "retained observation") || !strings.Contains(m.rowLines()[0], "observed uptime") {
		t.Fatal("old uptime masquerades as fresh")
	}
	m.adminReadFailed(&api.OperatorPublicError{Code: "permission_denied"})
	if len(m.rowLines()) != 0 {
		t.Fatal("failed Runtime read retained selectable metadata")
	}
}
func TestActivity277AuditHeaderSurvivesFarSelection(t *testing.T) {
	m := sharedScreenFixture("audit", "success", 80, 24)
	for i := 0; i < 40; i++ {
		m.audit.Rows = append(m.audit.Rows, api.OperatorAuditRow{RowID: fmt.Sprint(i), Actor: "fixture", Integrity: "unverified", Summary: "read observation"})
	}
	m.row = len(m.audit.Rows) - 1
	view := m.View()
	for _, s := range []string{"Audit: mixed", "Durable count unknown", "Source: operator/v2 Audit", "whole chain not reported"} {
		if !strings.Contains(view, s) {
			t.Fatalf("lost Audit scope: %s", s)
		}
	}
}

func TestActivity277QueueBadgeKeepsFullPlanInScopedDetail(t *testing.T) {
	m := sharedScreenFixture("queue", "success", 80, 24)
	plan := "queue-plan-update-check-0123456789abcdef0123456789abcdef"
	m.queue.Rows[0].RowID = "queue-row"
	m.queue.Rows[0].PlanID = &plan
	if !strings.HasPrefix(m.rowLines()[0], "▶ plan available") {
		t.Fatal("compact badge is hidden behind summary")
	}
	m.openNavigationItem()
	detail, ok := m.queueItemDetail()
	if !ok || !strings.Contains(strings.Join(detail, ""), plan) {
		t.Fatal("full admitted handle absent from detail")
	}
	m.epoch++
	detail, _ = m.queueItemDetail()
	if strings.Contains(strings.Join(detail, ""), plan) {
		t.Fatal("foreign Queue handle retained")
	}
}

func TestActivity277FailedIntegrityIsNeverHiddenInMixedRows(t *testing.T) {
	for _, other := range []string{"verified", "unverified"} {
		m := sharedScreenFixture("audit", "success", 80, 24)
		m.audit.Rows = []api.OperatorAuditRow{{Integrity: "failed"}, {Integrity: other}}
		if summary := m.activitySummary(); !strings.Contains(summary, "failed 1") || strings.Contains(summary, "Audit: verified rows") {
			t.Fatal(summary)
		}
	}
	m := sharedScreenFixture("inbox", "success", 80, 24)
	if !strings.Contains(m.activitySummary(), "loaded rows:") {
		t.Fatal("scope-free Inbox counts")
	}
}

func TestActivity277AuditRetainedAndPartialStayExplicitInCompactMono(t *testing.T) {
	withForcedColor(t, false)
	m := sharedScreenFixture("audit", "success", 80, 24)
	for i := 0; i < 40; i++ {
		m.audit.Rows = append(m.audit.Rows, api.OperatorAuditRow{RowID: fmt.Sprint(i), Integrity: "verified", Summary: "scoped row"})
	}
	m.row = len(m.audit.Rows) - 1
	now := time.Date(2026, 12, 15, 10, 0, 0, 0, time.UTC)
	m.observationClock = func() time.Time { return now }
	m.audit.Expiry = "2026-12-15T09:59:00.000Z"
	if !strings.Contains(m.View(), "Audit: retained verified rows") {
		t.Fatal("expired far-row Audit lost textual retained context")
	}
	m.audit.Expiry = "2100-01-01T00:00:00.000Z"
	m.audit.Complete = false
	m.observations = map[observationScope]observationPoll{m.observationScope(): {Observed: now, Displayed: now}}
	if !strings.Contains(m.View(), "Audit: partial verified rows") {
		t.Fatal("partial far-row Audit lost textual window context")
	}
}
