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
				"  Enabled: "+operatorSecurityYesNo(status.Enabled),
				"  Guarded tools available: "+operatorSecurityYesNo(status.GuardedToolsAvailable),
				"  Durable operations available: "+operatorSecurityYesNo(status.DurableOperationsAvailable),
			)
		case row.Tool != nil:
			lines = append(lines, "Tool: "+row.Tool.Name)
		case row.Resource != nil:
			label := "Resource"
			if row.Resource.Kind == "resource_template" {
				label = "Resource template"
			}
			lines = append(lines, label+": "+row.Resource.Name)
		}
	}
	return lines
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
			return "MCP snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "MCP snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core MCP source unavailable. Press F5/Ctrl+R to retry.", false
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
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "MCP read failed. Press F5/Ctrl+R to retry.", false
}
