package app

import (
	"errors"
	"fmt"
	"net/http"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorRoutesRows renders the Routes projection rows for display.
func operatorRoutesRows(rows []api.OperatorRoutesRow) []string {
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
		intent := ""
		if row.IntentOnly {
			intent = " [intent]"
		}
		running := "stopped"
		if row.RuntimeRunning {
			running = "running"
		}
		label := row.EndpointID
		if row.Label != "" {
			label = row.Label + " (" + row.EndpointID + ")"
		}
		lines = append(lines, fmt.Sprintf("%s: %s · %s port=%s%s",
			row.ServiceID, label, row.Provider, port, intent))
		lines = append(lines, fmt.Sprintf("  Protocol: %s · %s · %s", protocol, row.Kind, row.Exposure),
			fmt.Sprintf("  Route: %s · %s · runtime %s", row.State, row.ConfigSource, running))
		if row.Traefik != nil {
			lines = append(lines, fmt.Sprintf("  Traefik: router=%s service=%s tls=%s",
				row.Traefik.RouterName, row.Traefik.ServiceName, row.Traefik.TLS))
			if len(row.Traefik.EntryPoints) > 0 {
				lines = append(lines, "    Entry points: "+strings.Join(row.Traefik.EntryPoints, ", "))
			}
		}
	}
	return lines
}

// operatorRoutesReadFailure classifies Routes read errors for display.
func operatorRoutesReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Routes sign-in required.", true
		case "permission_denied":
			return "Routes access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Routes projection.", true
		case "binding_stale":
			return "Routes snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Routes snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Routes source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Routes sign-in required.", true
		case http.StatusForbidden:
			return "Routes access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Routes projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Routes read failed. Press F5/Ctrl+R to retry.", false
}
