package app

import (
	"errors"
	"net/http"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func operatorSecurityRows(rows []api.OperatorSecurityRow) []string {
	var lines []string
	for _, row := range rows {
		switch {
		case row.Policy != nil:
			policy := row.Policy
			lines = append(lines,
				"Runtime policy",
				"  Remote authentication required: "+operatorSecurityYesNo(policy.RemoteAuthRequired),
				"  Trust proxy headers: "+operatorSecurityYesNo(policy.TrustProxyHeaders),
				"  SSO enabled: "+operatorSecurityYesNo(policy.SSOEnabled),
				"  Local token configured: "+operatorSecurityYesNo(policy.LocalTokenConfigured),
				"  Local operator configured: "+operatorSecurityYesNo(policy.LocalOperatorConfigured),
				"  Force SSO: "+operatorSecurityYesNo(policy.ForceSSO),
				"  First run pending: "+operatorSecurityYesNo(policy.FirstRunPending),
				"  Credentials acknowledged: "+operatorSecurityYesNo(policy.CredentialsAcknowledged),
			)
		case row.Actor != nil:
			actor := row.Actor
			lines = append(lines, "Current actor: "+actor.ActorKind)
			lines = append(lines, operatorSecurityGrants("Effective grants", actor.Permissions)...)
		case row.Group != nil:
			group := row.Group
			title := "Built-in group: " + group.Label + " (" + group.GroupID + ")"
			if group.RequiredForRecovery {
				title += " · required for recovery"
			}
			lines = append(lines, title)
			lines = append(lines, operatorSecurityGrants("Template grants", group.Permissions)...)
		case row.Permission != nil:
			permission := row.Permission
			title := "Permission: " + permission.PermissionID + " · " + permission.Label
			lines = append(lines, title)
			if len(permission.Markers) > 0 {
				lines = append(lines, "  Markers: "+strings.Join(permission.Markers, ", "))
			}
		case row.Provider != nil:
			lines = append(lines, "Identity provider kind: "+row.Provider.ProviderKind)
		}
	}
	return lines
}

func operatorSecurityYesNo(active bool) string {
	if active {
		return "yes"
	}
	return "no"
}

func operatorSecurityGrants(title string, grants []string) []string {
	if len(grants) == 0 {
		return []string{"  " + title + ": none"}
	}
	if len(grants) == 1 && grants[0] == "*" {
		return []string{"  " + title + ": all (*)"}
	}
	lines := []string{"  " + title}
	for _, grant := range grants {
		lines = append(lines, "    "+grant)
	}
	return lines
}

// An authorization failure or a changed actor binding cannot vouch for the
// retained snapshot. Offline and ordinary source failures leave it stale.
func operatorSecurityReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Security sign-in required.", true
		case "permission_denied":
			return "Security access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Security projection.", true
		case "binding_stale":
			return "Security snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Security snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Security source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Security sign-in required.", true
		case http.StatusForbidden:
			return "Security access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Security projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Security read failed. Press F5/Ctrl+R to retry.", false
}
