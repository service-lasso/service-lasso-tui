package app

import (
	"errors"
	"net/http"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorSecurityRowsUseObservedPolicyAndPublicGrants(t *testing.T) {
	rows := []api.OperatorSecurityRow{
		{Policy: &api.OperatorSecurityPolicy{RemoteAuthRequired: true, FirstRunPending: true, LocalOperatorConfigured: true}},
		{Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read", "audit:read"}}},
		{Group: &api.OperatorSecurityGroup{Label: "Owner", GroupID: "owner", Permissions: []string{"*"}, RequiredForRecovery: true}},
		{Group: &api.OperatorSecurityGroup{Label: "Example", GroupID: "example", Permissions: []string{}}},
		{Permission: &api.OperatorSecurityPermission{PermissionID: "security:manage", Label: "Security administration", Markers: []string{"elevated", "recovery"}}},
		{Provider: &api.OperatorSecurityProvider{ProviderKind: "zitadel"}},
	}
	view := strings.Join(operatorSecurityRows(rows), "\n")
	for _, line := range []string{
		"Remote authentication required: yes", "Trust proxy headers: no", "SSO enabled: no",
		"Local token configured: no", "Local operator configured: yes", "Force SSO: no", "First run pending: yes",
		"Credentials acknowledged: no", "Current actor: local-token", "Effective grants", "workspace:read", "audit:read",
		"Built-in group: Owner (owner) · required for recovery", "Template grants: all (*)", "Template grants: none",
		"Permission: security:manage · Security administration", "Markers: elevated, recovery", "Identity provider kind: zitadel",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing Security data %q", line)
		}
	}
	if empty := operatorSecurityRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorSecurityReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required", RequestID: "private-sentinel"}, "Security sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied", RequestID: "private-sentinel"}, "Security access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Security projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound, Route: "private-sentinel"}, "This Core does not expose the Security projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Security snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Security snapshot is stale. Press F5/Ctrl+R to refresh.", true},
		{&api.OperatorPublicError{Code: "source_replaced"}, "Security snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Security source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
		{errors.New("private-sentinel"), "Security read failed. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorSecurityReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified Security failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}
