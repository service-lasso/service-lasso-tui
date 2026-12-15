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
	m.security.Rows = append(m.security.Rows, api.OperatorSecurityRow{Group: &api.OperatorSecurityGroup{Permissions: []string{"forbidden-template"}}}, api.OperatorSecurityRow{Permission: &api.OperatorSecurityPermission{PermissionID: "forbidden-catalogue"}})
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
	m.secretsBroker.Rows = []api.OperatorSecretsBrokerRow{{Ref: "demo/ref", Provider: "vault", Namespace: "demo", Status: "present", ServiceIDs: []string{"demo-api"}}, {Ref: "foreign/ref", ServiceIDs: []string{"demo-api-other"}}}
	view := strings.Join(m.rowLines(), "\n")
	if !strings.Contains(view, "demo/ref") || strings.Contains(view, "foreign/ref") || !strings.Contains(view, "reference=present") {
		t.Fatal(view)
	}
	m.service = "other"
	if len(m.rowLines()) != 0 {
		t.Fatal("service switch retained reference")
	}
	m.acceptPageSelection(m.ticket())
	m.secretsBroker.Complete = false
	view = strings.Join(m.rowLines(), "\n")
	if !strings.Contains(view, "inventory incomplete") || strings.Contains(view, "No references reported") {
		t.Fatal(view)
	}
	m.secretsBroker.Complete = true
	m.secretsBroker.Truncated = true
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
		if cmd != nil || !strings.Contains(m.warning, "Copy refused") {
			t.Fatalf("%s allowed copy: %s", resolution, m.warning)
		}
	}
}

func TestServiceParitySectionsOwnKeysOnlyAtL2(t *testing.T) {
	for _, tc := range []struct{ key, journey string }{{"p", "service_access"}, {"k", "service_secrets"}} {
		m := sharedScreenFixture("detail", "success", 80, 24)
		m.ctx = context.Background()
		next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(tc.key)})
		got := next.(operatorModel)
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
