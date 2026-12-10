package app

import (
	"errors"
	"net/http"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorInstalledRowsDisplayLifecycleState(t *testing.T) {
	version := "2026.12.7-abcdef0"
	rows := []api.OperatorInstalledRow{
		{ServiceID: "app", DisplayName: "Application", Role: "service", DeclaredVersion: "1.2.3", Installed: true, Configured: true, Running: true, InstalledVersion: &version},
		{ServiceID: "provider", DisplayName: "Provider", Role: "provider", DeclaredVersion: "2.0.0", Installed: false, Configured: false, Running: false, InstalledVersion: nil},
	}
	view := strings.Join(operatorInstalledRows(rows), "\n")
	for _, line := range []string{
		"app: Application [service]",
		"Declared: 1.2.3 (installed: 2026.12.7-abcdef0) · installed, configured, running",
		"provider: Provider [provider]",
		"Declared: 2.0.0 · not installed",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing Installed data %q", line)
		}
	}
	if empty := operatorInstalledRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorInstalledReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required"}, "Installed sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied"}, "Installed access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Installed projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound}, "This Core does not expose the Installed projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Installed snapshot is stale. Press r to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Installed snapshot is stale. Press r to refresh.", true},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Installed source unavailable. Press r to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press r to retry.", false},
		{errors.New("unknown"), "Installed read failed. Press r to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorInstalledReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified Installed failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}
