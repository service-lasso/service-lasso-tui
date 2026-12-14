package app

import (
	"errors"
	"net/http"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorNetworkRowsDisplayEndpointAllocationAndProtocol(t *testing.T) {
	protocol := "http"
	port := 18445
	rows := []api.OperatorNetworkRow{
		{ServiceID: "app", EndpointID: "http", Label: "Web API", Protocol: &protocol, Port: &port, Exposure: "public", Kind: "network", Source: "manifest.endpoints", Allocated: true},
		{ServiceID: "app", EndpointID: "remote", Label: "Remote", Protocol: nil, Port: nil, Exposure: "lan", Kind: "url", Source: "manifest.urls", Allocated: false},
	}
	view := strings.Join(operatorNetworkRows(rows), "\n")
	for _, line := range []string{
		"app: Web API (http) port=18445 [public] (allocated)",
		"Protocol: http · network · manifest.endpoints",
		"app: Remote (remote) port=unknown [lan] (not allocated)",
		"Protocol: unknown",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing Network data %q", line)
		}
	}
	if empty := operatorNetworkRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorNetworkReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required"}, "Network sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied"}, "Network access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the Network projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound}, "This Core does not expose the Network projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "Network snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "Network snapshot is stale. Press F5/Ctrl+R to refresh.", true},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core Network source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
		{errors.New("unknown"), "Network read failed. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorNetworkReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified Network failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}
