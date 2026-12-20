package app

import (
	"errors"
	"net/http"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorRoutesRowsDisplayProviderAndTraefikMetadata(t *testing.T) {
	protocol := "http"
	port := 18445
	rows := []api.OperatorRoutesRow{
		{ServiceID: "app", EndpointID: "http", Label: "Web API", Provider: "traefik", Kind: "network", Exposure: "public", ConfigSource: "generated-config", State: "pending", Protocol: &protocol, Port: &port, IntentOnly: true, RuntimeRunning: false, Traefik: &api.OperatorRouteTraefik{RouterName: "app-http", ServiceName: "app-http-svc", TLS: "enabled", EntryPoints: []string{"websecure"}}},
		{ServiceID: "app", EndpointID: "volume", Label: "Data volume", Provider: "unsupported", Protocol: nil, Port: nil, IntentOnly: false, RuntimeRunning: false, Traefik: nil},
	}
	view := strings.Join(operatorRoutesRows(rows), "\n")
	for _, line := range []string{
		"app: Web API (http) · traefik port=18445 [intent]",
		"Protocol: http · network · public",
		"Route: pending · generated-config · runtime stopped",
		"Traefik: router=app-http service=app-http-svc tls=enabled",
		"Entry points: websecure",
		"app: Data volume (volume) · unsupported port=unknown",
		"Protocol: unknown",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing Routes data %q", line)
		}
	}
	if strings.Contains(view, "Traefik: router=") && !strings.Contains(view, "app-http") {
		t.Fatal("Traefik metadata incorrect")
	}
	if empty := operatorRoutesRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorRoutesReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required"}, "Routes sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied"}, "Routes access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Routes projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound}, "This Core does not expose the Routes projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Routes snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Routes snapshot is stale. Press F5/Ctrl+R to refresh.", true},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Routes source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
		{errors.New("unknown"), "Routes read failed. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorRoutesReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified Routes failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}
