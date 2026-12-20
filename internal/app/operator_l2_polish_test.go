package app

import (
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOverviewDoesNotRenderUnthemedHealthBlocks(t *testing.T) {
	m := serviceDetailsModel(120, 40)
	m.detail.Summary.HealthStatus = "healthy"
	checks := &api.OperatorServiceChecks{Samples: []api.OperatorCheckSample{{Passed: true}, {Passed: true}, {Passed: false}}}
	m.workspace = operatorWorkspace{Ticket: m.ticket(), Service: m.service, Checks: checks}
	for _, theme := range []string{"dark", "light"} {
		t.Run(theme, func(t *testing.T) {
			withForcedColor(t, true)
			if err := SetOperatorTheme(theme); err != nil {
				t.Fatal(err)
			}
			body := ansi.Strip(strings.Join(m.serviceOverviewPanels(100), "\n"))
			if !strings.Contains(body, "Health") || !strings.Contains(body, "healthy") {
				t.Fatalf("health fact missing: %s", body)
			}
			if strings.ContainsAny(body, "█▁") {
				t.Fatalf("unthemed health sparkline remained: %s", body)
			}
		})
	}
	t.Run("mono", func(t *testing.T) {
		withForcedColor(t, false)
		t.Setenv("NO_COLOR", "1")
		body := ansi.Strip(strings.Join(m.serviceOverviewPanels(100), "\n"))
		if strings.ContainsAny(body, "█▁") {
			t.Fatalf("mono health sparkline remained: %s", body)
		}
	})
}

func TestServiceAccessFactAndPermissionColumnsStayAlignedAndBounded(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		m := serviceDetailsModel(size[0], size[1])
		m.journey = "service_access"
		m.serviceSecurity = operatorPageState[api.OperatorSecurityRow]{
			Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z",
			Rows: []api.OperatorSecurityRow{{Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read", "security:manage", "config:write"}}}},
		}
		m.acceptPageSelection(m.ticket())
		lines := strings.Split(ansi.Strip(m.View()), "\n")
		grantsCol, actorEnd, permissionCol := -1, -1, -1
		for _, line := range lines {
			if idx := strings.Index(line, "SERVICE GRANTS"); idx >= 0 {
				grantsCol = ansi.StringWidth(line[:idx])
			}
			if idx := strings.Index(line, "local-token"); idx >= 0 {
				actorEnd = ansi.StringWidth(line[:idx]) + len("local-token")
			}
			if strings.Contains(line, "workspace:read") && strings.Contains(line, "security:manage") {
				idx := strings.Index(line, "security:manage")
				permissionCol = ansi.StringWidth(line[:idx])
			}
		}
		if gap := grantsCol - actorEnd; gap < 2 || gap > 8 {
			t.Fatalf("unexpected actor-to-grants gap %d at %v", gap, size)
		}
		if grantsCol < 0 || permissionCol < 0 || grantsCol != permissionCol {
			t.Fatalf("access columns misaligned at %v: grants=%d permissions=%d", size, grantsCol, permissionCol)
		}
	}
}

func TestOverviewOmitsOrphanHeadingAtBottomOfViewport(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	for i := 0; i < 6; i++ {
		m.detail.Dependencies = append(m.detail.Dependencies, api.OperatorEdge{FromServiceID: m.service, ToServiceID: "dep", State: "satisfied"})
	}
	width, height := m.serviceContentWidth(), m.serviceContentHeight()
	extent := 0
	for _, row := range m.serviceOverviewPanels(width) {
		extent += len(wrapServiceLine(row, width))
	}
	sawActionsRow := false
	for row := 0; row <= extent; row++ {
		m.row = row
		body := m.serviceOverviewBody(width, height)
		if len(body) > 0 && serviceOverviewHeadingLine(body[len(body)-1]) {
			t.Fatalf("orphan heading %q at scroll %d", ansi.Strip(body[len(body)-1]), row)
		}
		if strings.Contains(ansi.Strip(strings.Join(body, "\n")), "Action availability is not reported.") {
			sawActionsRow = true
		}
	}
	if !sawActionsRow {
		t.Fatal("actions content unreachable by scrolling")
	}
}

func TestServiceTaskReviewRetainsDisplayNameAndStateBadge(t *testing.T) {
	m := serviceDetailsModel(120, 40)
	m.detail.Summary.DisplayName = "Echo Service"
	m.detail.Summary.Running = "yes"
	m.detail.Summary.HealthStatus = "healthy"
	m.acceptPageSelection(m.ticket())
	m.journey = "lifecycle"
	m.invalidate()
	if m.detail != nil {
		t.Fatal("invalidate retained live detail")
	}
	phrase, id, expiry := "confirm service-stop 0123456789abcdef0123456789abcdef", "confirmation", "2100-01-01T00:00:00.000Z"
	m.navigationTaskOpen = true
	m.draft = operatorDraft{
		Dirty: true, Action: "service_stop", Service: m.service,
		Preview: &api.OperatorPreview{
			PlanID: "plan", ServiceID: m.service, ActionID: "service_stop",
			Availability: api.OperatorAvailability{Supported: true, Available: true},
			Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expiry},
			ExpiresAt:    expiry,
		},
	}
	view := ansi.Strip(m.View())
	for _, want := range []string{"@nginx · Echo Service · L3 · Stop service", "● Running", phrase} {
		if !strings.Contains(view, want) {
			t.Fatalf("review frame missing %q:\n%s", want, view)
		}
	}
	for _, want := range []string{"@nginx · Echo Service", "● Running", "L3 · Stop service", phrase} {
		if !strings.Contains(view, want) {
			t.Fatalf("review frame missing %q:\n%s", want, view)
		}
	}
	m.acceptPageSelection(m.ticket())
	m.serviceShortcutAction = "service_stop"
	m.workspace = operatorWorkspace{}
	modal := ansi.Strip(m.View())
	if !strings.Contains(modal, "@nginx · Echo Service") || !strings.Contains(modal, "● Running") || !strings.Contains(modal, "L3 · Stop service") || !strings.Contains(modal, phrase) {
		t.Fatalf("confirmation modal frame missing title, badge or phrase:\n%s", modal)
	}
	if m.draft.Preview.Confirmation.PhraseKey == nil || *m.draft.Preview.Confirmation.PhraseKey != phrase {
		t.Fatal("confirmation phrase changed")
	}
}
