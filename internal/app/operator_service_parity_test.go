package app

import (
	"context"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestServiceAccessNeverPromotesTemplatesToGrants(t *testing.T) {
	m := sharedScreenFixture("service_access", "success", 80, 24)
	m.serviceSecurity.Rows = append(m.serviceSecurity.Rows, api.OperatorSecurityRow{Group: &api.OperatorSecurityGroup{Permissions: []string{"forbidden-template"}}}, api.OperatorSecurityRow{Permission: &api.OperatorSecurityPermission{PermissionID: "forbidden-catalogue"}})
	view := strings.Join(m.rowLines(), "\n")
	for _, want := range []string{"Current actor kind: local-token", "runtime scope", "workspace:read", "Service-specific grants: not reported by Core"} {
		if !strings.Contains(view, want) {
			t.Fatalf("missing %q", want)
		}
	}
	if strings.Contains(view, "forbidden") {
		t.Fatal("catalogue/group became a grant")
	}
	m.binding = selectedOperatorTestContext("other")
	if len(m.rowLines()) != 0 {
		t.Fatal("actor switch retained previous permissions")
	}
}

func TestServiceSecretsExactMembershipAndIncompleteEmpty(t *testing.T) {
	m := sharedScreenFixture("service_secrets", "success", 120, 36)
	m.serviceBroker.Rows = []api.OperatorSecretsBrokerRow{{Ref: "demo/ref", Provider: "vault", Namespace: "demo", Status: "present", ServiceIDs: []string{"demo-api"}}, {Ref: "foreign/ref", ServiceIDs: []string{"demo-api-other"}}}
	view := strings.Join(m.rowLines(), "\n")
	if !strings.Contains(view, "demo/ref") || strings.Contains(view, "foreign/ref") || !strings.Contains(view, "reference=present") {
		t.Fatal(view)
	}
	m.service = "other"
	if len(m.rowLines()) != 0 {
		t.Fatal("service switch retained reference")
	}
	m.acceptPageSelection(m.ticket())
	m.serviceBroker.Complete = false
	view = strings.Join(m.rowLines(), "\n")
	if !strings.Contains(view, "inventory incomplete") || strings.Contains(view, "No references reported") {
		t.Fatal(view)
	}
	m.serviceBroker.Complete = true
	m.serviceBroker.Truncated = true
	if strings.Contains(strings.Join(m.rowLines(), "\n"), "No references reported") {
		t.Fatal("truncation asserted empty inventory")
	}
}

func TestVariableCopiesAlwaysRefusedWithoutPublicValue(t *testing.T) {
	for _, resolution := range []string{"set", "unset", "masked"} {
		m := sharedScreenFixture("variables", "success", 80, 24)
		m.variables.Rows = []api.OperatorVariable{{Name: "PRIVATE", Scope: "service", Resolution: resolution}}
		m.variables.Expiry = time.Now().Add(time.Hour).Format(time.RFC3339Nano)
		m.acceptPageSelection(m.ticket())
		next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("y")})
		m = next.(operatorModel)
		if cmd != nil || !strings.Contains(m.variableCopyNotice, "Copy refused") {
			t.Fatalf("%s allowed copy: %s", resolution, m.variableCopyNotice)
		}
	}
}

func TestServiceParitySectionsOwnKeysOnlyAtL2(t *testing.T) {
	for _, tc := range []struct{ key, journey string }{{"p", "service_access"}, {"k", "service_secrets"}} {
		m := sharedScreenFixture("detail", "success", 80, 24)
		m.ctx = context.Background()
		next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(tc.key)})
		got := next.(operatorModel)
		if tc.key == "k" {
			found := false
			for _, binding := range m.bindings().ForScope(m.keyScope()) {
				for _, key := range binding.Keys.Keys() {
					if key == "k" {
						found = true
						if binding.Help != "k Secrets" {
							t.Fatalf("Secrets key advertised as %q", binding.Help)
						}
					}
				}
			}
			if !found {
				t.Fatal("Secrets absent from generated binding registry")
			}
		}
		if got.journey != tc.journey || got.service != "demo-api" || got.navigationLevel() != 2 {
			t.Fatalf("%s: %s", tc.key, got.journey)
		}
		root := sharedScreenFixture("overview", "success", 80, 24)
		next, _ = root.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(tc.key)})
		if next.(operatorModel).journey == tc.journey {
			t.Fatal("service key escaped level")
		}
	}
}

func TestServiceProjectionPagesDoNotReplaceAdminCursor(t *testing.T) {
	m := sharedScreenFixture("security", "success", 80, 24)
	adminNext, serviceNext := "admin-cursor", "service-cursor"
	m.security.Next = &adminNext
	m.secretsBroker.Next = &adminNext
	expiry := "2100-01-01T00:00:00.000Z"
	securityPage := api.OperatorPage[api.OperatorSecurityRow]{SnapshotID: "service-snapshot", SourceRevision: "revision", ExpiresAt: expiry, NextCursor: &serviceNext, Rows: []api.OperatorSecurityRow{{RowID: "actor", Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read"}}}}}
	brokerPage := api.OperatorPage[api.OperatorSecretsBrokerRow]{SnapshotID: "broker-snapshot", SourceRevision: "revision", ExpiresAt: expiry, NextCursor: &serviceNext, Rows: []api.OperatorSecretsBrokerRow{{RowID: "demo/ref", Ref: "demo/ref", ServiceIDs: []string{"demo-api"}}}}
	for _, tc := range []struct {
		journey string
		data    any
	}{{"service_access", securityPage}, {"service_secrets", brokerPage}} {
		m.journey = tc.journey
		m.service = "demo-api"
		if err := m.applyLoaded(operatorLoaded{Ticket: m.ticket(), Data: tc.data}); err != nil {
			t.Fatal(err)
		}
		m.acceptPageSelection(m.ticket())
		if got := m.nextCursor(); got == nil || *got != serviceNext {
			t.Fatal("service cursor lost")
		}
	}
	if *m.security.Next != adminNext || *m.secretsBroker.Next != adminNext || m.security.Snapshot == "service-snapshot" {
		t.Fatal("service read replaced Admin cursor")
	}
	m.journey = "security"
	m.service = ""
	m.acceptPageSelection(m.ticket())
	if got := m.nextCursor(); got == nil || *got != adminNext {
		t.Fatal("Admin cursor no longer independent")
	}
}

func TestVariableRefusalDoesNotReadExpiredMaskOrEscapeSection(t *testing.T) {
	m := sharedScreenFixture("variables", "success", 80, 24)
	m.ctx = context.Background()
	m.variables.Rows = []api.OperatorVariable{{Resolution: "masked"}}
	m.variables.Expiry = "2000-01-01T00:00:00Z"
	m.acceptPageSelection(m.ticket())
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("y")})
	m = next.(operatorModel)
	if cmd != nil || strings.Contains(m.variableCopyNotice, "masked") {
		t.Fatal("expired row selected")
	}
	m.navigationGo("service_access", false)
	if m.variableCopyNotice != "" || m.warning != "" {
		t.Fatal("refusal escaped Variables")
	}
}
