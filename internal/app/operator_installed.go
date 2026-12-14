package app

import (
	"errors"
	"fmt"
	"net/http"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorInstalledRows renders the Installed projection rows for display.
func operatorInstalledRows(rows []api.OperatorInstalledRow) []string {
	var lines []string
	for _, row := range rows {
		state := []string{"not installed"}
		if row.Installed {
			state[0] = "installed"
		}
		if row.Configured {
			state = append(state, "configured")
		}
		if row.Running {
			state = append(state, "running")
		}
		declared := "not declared"
		if row.DeclaredVersion != nil {
			declared = *row.DeclaredVersion
		}
		installedVer := ""
		if row.InstalledVersion != nil {
			installedVer = fmt.Sprintf(" (installed: %s)", *row.InstalledVersion)
		}
		lines = append(lines, fmt.Sprintf("%s: %s [%s]",
			row.ServiceID, row.Name, row.Role))
		lines = append(lines, fmt.Sprintf("  Declared: %s%s · %s",
			declared, installedVer, strings.Join(state, ", ")))
	}
	return lines
}

// operatorInstalledReadFailure classifies Installed read errors for display.
func operatorInstalledReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Installed sign-in required.", true
		case "permission_denied":
			return "Installed access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Installed projection.", true
		case "binding_stale":
			return "Installed snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Installed snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Installed source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Installed sign-in required.", true
		case http.StatusForbidden:
			return "Installed access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Installed projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Installed read failed. Press F5/Ctrl+R to retry.", false
}
