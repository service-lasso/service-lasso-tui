package app

import (
	"encoding/json"
	"fmt"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

type shellGoldenTB struct{ testing.TB }

func (t shellGoldenTB) Name() string { return "golden/" + t.TB.Name() }

func sharedScreenFixture(journey, state string, width, height int) operatorModel {
	m := dashboardTestModel()
	m.journey = journey
	m.width = width
	m.height = height
	m.connection = "scratch"
	m.service = ""
	ready := api.OperatorAvailability{Supported: true, Available: true}
	if operatorJourneyNeedsService(journey) {
		m.service = "demo-api"
	}
	m.fleet = fleetAppFixture(true, false)
	m.inbox = operatorPageState[api.OperatorInboxRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorInboxRow{{ServiceID: "demo-api", Source: "runtime", Kind: "system", Status: "unread", Visibility: "visible", CreatedAt: "2026-12-15T10:00:00Z", Summary: "Runtime observation available"}}}
	m.queue = operatorPageState[api.OperatorQueueRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorQueueRow{{ServiceID: "demo-api", Kind: "failed_check", Status: "pending", Summary: "Review failed check"}}}
	m.audit = operatorPageState[api.OperatorAuditRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorAuditRow{{Time: "2026-12-15T10:00:00Z", Actor: "local-token", Action: "read", Status: "success", Integrity: "verified", Summary: "Observed read"}}}
	m.security = operatorPageState[api.OperatorSecurityRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorSecurityRow{{Policy: &api.OperatorSecurityPolicy{RemoteAuthRequired: true, CredentialsAcknowledged: true}}, {Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read", "security:manage"}}}}}
	m.routes = operatorPageState[api.OperatorRoutesRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorRoutesRow{{ServiceID: "demo-api", Label: "HTTP", Kind: "endpoint", Protocol: ptrScreen("http"), State: "available", Exposure: "local"}}}
	m.catalog = operatorPageState[api.OperatorCatalogRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorCatalogRow{{PackageID: "demo-package", DisplayName: "Demo package", Category: "tools", Approved: true}}}
	m.instances = operatorPageState[api.OperatorInstanceRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00Z", Rows: []api.OperatorInstanceRow{{Name: "Scratch runtime", ID: "sl_0123456789abcdef", Status: "running"}}}
	m.config = &api.OperatorConfigForm{ServiceID: m.service, Availability: ready, Fields: []api.OperatorField{{Selector: "PORT", Type: "integer", Value: json.RawMessage("18080"), Availability: ready}, {Selector: "ENABLED", Type: "boolean", Value: json.RawMessage("true"), Readonly: true, Availability: ready}}}
	if journey == "detail" {
		detail := serviceDetailsModel(width, height)
		detail.service = "demo-api"
		detail.detail.Summary.ServiceID = "demo-api"
		detail.detail.Summary.DisplayName = "Demo API"
		m.detail = detail.detail
	}
	if journey == "logs" {
		logs := logsViewTestModel()
		m.logs = logs.logs
		m.logs.Expiry = "2100-01-01T00:00:00Z"
		m.service = logs.service
	}
	switch state {
	case "loading":
		m.loading = true
	case "error":
		m.errorText = "Source unavailable; retained observation needs refresh"
	case "stale":
		m.services.Stale = true
		m.inbox.Stale = true
		m.queue.Stale = true
		m.audit.Stale = true
		m.security.Stale = true
		m.routes.Stale = true
		m.catalog.Stale = true
		m.instances.Stale = true
		m.logs.Stale = true
		m.warning = "Stale retained observation; refresh required"
	case "empty":
		m.services.Rows = nil
		m.fleet = nil
		m.inbox.Rows = nil
		m.queue.Rows = nil
		m.audit.Rows = nil
		m.security.Rows = nil
		m.routes.Rows = nil
		m.catalog.Rows = nil
		m.instances.Rows = nil
		m.logs.Rows = nil
		m.config.Fields = nil
		m.detail = nil
	}
	m.acceptPageSelection(m.ticket())
	return m
}
func ptrScreen(s string) *string { return &s }

func TestSharedScreenGoldens(t *testing.T) {
	withForcedColor(t, false)
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault); SetOperatorASCII(false) })
	for _, theme := range []string{"dark", "light", "mono"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			for _, state := range []string{"loading", "empty", "stale", "error", "success"} {
				t.Run(fmt.Sprintf("%s/%dx%d/%s", theme, size[0], size[1], state), func(t *testing.T) {
					if theme == "mono" {
						t.Setenv("NO_COLOR", "1")
					} else {
						_ = SetOperatorTheme(theme)
					}
					screens := []string{}
					for _, journey := range operatorViews {
						m := sharedScreenFixture(journey, state, size[0], size[1])
						view := ansi.Strip(m.View())
						assertScreenBounds(t, view, size[0], size[1])
						screens = append(screens, "=== "+journey+" ===\n"+view)
					}
					teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(screens, "\n\n")))
				})
			}
		}
	}
}
func assertScreenBounds(t *testing.T, view string, width, height int) {
	t.Helper()
	lines := strings.Split(view, "\n")
	if len(lines) > height {
		t.Fatalf("height overflow %d>%d", len(lines), height)
	}
	for _, line := range lines {
		if ansi.StringWidth(line) > width {
			t.Fatalf("width overflow %q", line)
		}
	}
}
func TestSharedScreenResizeAndASCII(t *testing.T) {
	withForcedColor(t, false)
	SetOperatorASCII(true)
	t.Cleanup(func() { SetOperatorASCII(false) })
	for width := 60; width <= 220; width += 5 {
		for height := 20; height <= 60; height += 4 {
			for _, journey := range operatorViews {
				m := sharedScreenFixture(journey, "success", width, height)
				view := m.View()
				assertScreenBounds(t, view, width, height)
				if strings.ContainsAny(view, "╭╮╰╯┌┐└┘│─●○▲■✕") {
					t.Fatalf("non-ASCII chrome %s at %dx%d", journey, width, height)
				}
			}
		}
	}
}
func TestStructuredPresentationPreservesSemanticRows(t *testing.T) {
	for _, journey := range []string{"config", "inbox"} {
		m := sharedScreenFixture(journey, "success", 80, 24)
		before := strings.Join(m.rowLines(), "\n")
		view := m.View()
		if before != strings.Join(m.rowLines(), "\n") {
			t.Fatal("render changed semantic rows")
		}
		for _, heading := range map[string][]string{"config": {"NAME", "VALUE", "TYPE", "STATE"}, "inbox": {"TIME", "SOURCE", "MESSAGE", "STATE"}}[journey] {
			if !strings.Contains(view, heading) {
				t.Fatalf("missing %s", heading)
			}
		}
	}
}

func TestFleetInspectorKeepsCompleteObservedReasons(t *testing.T) {
	withForcedColor(t, false)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := sharedScreenFixture("fleet", "success", size[0], size[1])
		blocked, already := "dependency_blocked", "no_mutation_required"
		m.fleet.MutationBindings[0].Availability = api.OperatorAvailability{Supported: true, ReasonCode: &blocked}
		m.fleet.MutationBindings[1].Availability = api.OperatorAvailability{Supported: true, ReasonCode: &already}
		for row := 0; row < 2; row++ {
			m.row = row
			view := m.View()
			for _, want := range []string{"dependencies blocked", "already in requested state", "Scope: runtime", "Effect:", "Fleet actions", "Selected action"} {
				if !strings.Contains(view, want) {
					t.Fatalf("%dx%d missing %q: %s", size[0], size[1], want, ansi.Strip(view))
				}
			}
		}
	}
}
