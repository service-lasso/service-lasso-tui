package app

import (
	"errors"
	"net/http"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorMcpRowsDisplayTransportModeAndCapabilities(t *testing.T) {
	rows := []api.OperatorMcpRow{
		{Status: &api.OperatorMcpStatus{Mode: "read-only", Enabled: true, GuardedToolsAvailable: false, DurableOperationsAvailable: false}},
		{Tool: &api.OperatorMcpTool{Name: "service_lasso_list_services"}},
		{Tool: &api.OperatorMcpTool{Name: "service_lasso_start"}},
		{Resource: &api.OperatorMcpResource{Name: "Service inventory"}},
		{Resource: &api.OperatorMcpResource{Kind: "resource_template", Name: "Service details"}},
	}
	view := strings.Join(operatorMcpRows(rows), "\n")
	for _, line := range []string{
		"MCP transport mode: read-only",
		"Enabled: yes",
		"Guarded tools available: no",
		"Durable operations available: no",
		"Tool: service_lasso_list_services",
		"Tool: service_lasso_start",
		"Resource: Service inventory",
		"Resource template: Service details",
	} {
		if !strings.Contains(view, line) {
			t.Errorf("missing MCP data %q", line)
		}
	}
	if empty := operatorMcpRows(nil); len(empty) != 0 {
		t.Fatal("empty projection generated synthetic data")
	}
}

func TestOperatorMcpReadFailureIsFinite(t *testing.T) {
	cases := []struct {
		err   error
		want  string
		clear bool
	}{
		{&api.OperatorPublicError{Code: "authentication_required", RequestID: "private-sentinel"}, "MCP sign-in required.", true},
		{&api.OperatorPublicError{Code: "permission_denied", RequestID: "private-sentinel"}, "MCP access denied.", true},
		{&api.OperatorPublicError{Code: "not_found"}, "This Core does not expose the MCP projection.", true},
		{&api.OperatorError{Stage: "http", Status: http.StatusNotFound, Route: "private-sentinel"}, "This Core does not expose the MCP projection.", true},
		{&api.OperatorPublicError{Code: "snapshot_expired"}, "MCP snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "binding_stale"}, "MCP snapshot is stale. Press F5/Ctrl+R to refresh.", true},
		{&api.OperatorPublicError{Code: "source_replaced"}, "MCP snapshot is stale. Press F5/Ctrl+R to refresh.", false},
		{&api.OperatorPublicError{Code: "source_unavailable"}, "Core MCP source unavailable. Press F5/Ctrl+R to retry.", false},
		{&api.OperatorError{Stage: "transport"}, "Core connection unavailable. Press F5/Ctrl+R to retry.", false},
		{errors.New("private-sentinel"), "MCP read failed. Press F5/Ctrl+R to retry.", false},
	}
	for _, tc := range cases {
		if got, clear := operatorMcpReadFailure(tc.err); got != tc.want || clear != tc.clear {
			t.Errorf("classified MCP failure = %q, clear %t, want %q, clear %t", got, clear, tc.want, tc.clear)
		}
	}
}
