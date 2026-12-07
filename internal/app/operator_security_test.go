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
		err  error
		want string
	}{
		{&api.OperatorPublicError{Code: "authentication_required", RequestID: "private-sentinel"}, "Security sign-in required."},
		{&api.OperatorPublicError{Code: "permission_denied", RequestID: "private-sentinel"}, "Security access denied."},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Security projection."},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound, Route: "private-sentinel"}, "This Core does not expose the Security projection."},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Security snapshot is stale. Press r to refresh."},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Security snapshot is stale. Press r to refresh."},
		{&api.OperatorPublicError{Code: "source_replaced"}, "Security snapshot is stale. Press r to refresh."},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Security source unavailable. Press r to retry."},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press r to retry."},
		{errors.New("private-sentinel"), "Security read failed. Press r to retry."},
	}
	for _, tc := range cases {
		if got := operatorSecurityReadFailure(tc.err); got != tc.want {
			t.Errorf("classified Security failure = %q, want %q", got, tc.want)
		}
	}
}
