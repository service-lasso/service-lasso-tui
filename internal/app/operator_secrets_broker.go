package app

import (
	"errors"
	"net/http"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorSecretsBrokerRows renders only reference metadata. Secret values,
// hashes and prefixes are never part of the projection or the DTO.
func operatorSecretsBrokerRows(rows []api.OperatorSecretsBrokerRow) []string {
	var lines []string
	for _, row := range rows {
		lines = append(lines, row.Ref+" ["+row.Status+"]")
		lines = append(lines, "  Provider: "+row.Provider+" · Namespace: "+row.Namespace)
		if len(row.ServiceIDs) == 0 {
			lines = append(lines, "  Consuming services: none")
		} else {
			lines = append(lines, "  Consuming services: "+strings.Join(row.ServiceIDs, ", "))
		}
	}
	return lines
}

func operatorSecretsBrokerReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Secrets Broker sign-in required.", true
		case "permission_denied":
			return "Secrets Broker access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Secrets Broker projection.", true
		case "binding_stale":
			return "Secrets Broker snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Secrets Broker snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Secrets Broker source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Secrets Broker sign-in required.", true
		case http.StatusForbidden:
			return "Secrets Broker access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Secrets Broker projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Secrets Broker read failed. Press F5/Ctrl+R to retry.", false
}
