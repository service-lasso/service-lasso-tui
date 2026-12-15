package app

import (
	"errors"
	"fmt"
	"net/http"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorNetworkRows renders the Network projection rows for display.
func operatorNetworkRows(rows []api.OperatorNetworkRow) []string {
	var lines []string
	for _, row := range rows {
		protocol := "unknown"
		if row.Protocol != nil {
			protocol = *row.Protocol
		}
		port := "unknown"
		if row.Port != nil {
			port = fmt.Sprintf("%d", *row.Port)
		}
		allocation := "not allocated"
		if row.Allocated {
			allocation = "allocated"
		}
		label := row.EndpointID
		if row.Label != "" {
			label = row.Label + " (" + row.EndpointID + ")"
		}
		lines = append(lines, fmt.Sprintf("%s: %s port=%s [%s] (%s)",
			row.ServiceID, label, port, row.Exposure, allocation))
		lines = append(lines, fmt.Sprintf("  Protocol: %s · %s · %s", protocol, row.Kind, row.Source))
	}
	return lines
}

// operatorNetworkReadFailure classifies Network read errors for display.
func operatorNetworkReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Network sign-in required.", true
		case "permission_denied":
			return "Network access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Network projection.", true
		case "binding_stale":
			return "Network snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Network snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Network source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Network sign-in required.", true
		case http.StatusForbidden:
			return "Network access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Network projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Network read failed. Press F5/Ctrl+R to retry.", false
}
