package app

import (
	"errors"
	"net/http"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorMcpRows renders the MCP projection rows for display.
func operatorMcpRows(rows []api.OperatorMcpRow) []string {
	var lines []string
	for _, row := range rows {
		switch {
		case row.Status != nil:
			status := row.Status
			lines = append(lines,
				"MCP transport mode: "+status.Mode,
				"  Enabled: "+operatorMcpYesNo(status.Enabled),
				"  Guarded tools available: "+operatorMcpYesNo(status.GuardedToolsAvailable),
				"  Durable operations available: "+operatorMcpYesNo(status.DurableOperationsAvailable),
			)
		case row.Tool != nil:
			tool := row.Tool
			guarded := ""
			if tool.Guarded {
				guarded = " [guarded]"
			}
			lines = append(lines, "Tool: "+tool.Name+guarded)
		case row.Resource != nil:
			lines = append(lines, "Resource: "+row.Resource.Name)
		}
	}
	return lines
}

func operatorMcpYesNo(active bool) string {
	if active {
		return "yes"
	}
	return "no"
}

// operatorMcpReadFailure classifies MCP read errors for display.
func operatorMcpReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "MCP sign-in required.", true
		case "permission_denied":
			return "MCP access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the MCP projection.", true
		case "binding_stale":
			return "MCP snapshot is stale. Press r to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "MCP snapshot is stale. Press r to refresh.", false
		case "source_unavailable":
			return "Core MCP source unavailable. Press r to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "MCP sign-in required.", true
		case http.StatusForbidden:
			return "MCP access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the MCP projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press r to retry.", false
		}
	}
	return "MCP read failed. Press r to retry.", false
}
