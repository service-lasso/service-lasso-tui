package app

import (
	"fmt"
	"slices"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m operatorModel) serviceAccessRows() []string {
	rows := []string{"Service-specific grants: not reported by Core"}
	for _, row := range m.serviceSecurity.Rows {
		if row.Actor != nil {
			rows = append(rows, "Current actor kind: "+row.Actor.ActorKind, "Effective permissions (runtime scope):")
			for _, permission := range row.Actor.Permissions {
				rows = append(rows, "  "+permission)
			}
		}
	}
	if !m.serviceSecurity.Complete {
		rows = append(rows, "Actor projection incomplete; load remaining pages")
	}
	return rows
}

func (m operatorModel) serviceSecretsRows() []string {
	rows := []string{"Mapping/provider lifecycle/WebDAV grants: not reported by Core"}
	count := 0
	for _, row := range m.serviceBroker.Rows {
		if !slices.Contains(row.ServiceIDs, m.service) {
			continue
		}
		count++
		rows = append(rows, fmt.Sprintf("%s · provider=%s · namespace=%s · reference=%s", row.Ref, row.Provider, row.Namespace, row.Status))
	}
	if count == 0 {
		if m.serviceBroker.Complete && !m.serviceBroker.Truncated {
			rows = append(rows, "No references reported for this service in this snapshot.")
		} else {
			rows = append(rows, "No matching references on loaded pages; inventory incomplete.")
		}
	}
	return rows
}

// The admitted DTO has no values or visibility/source evidence. This helper is
// shared with the Admin Variables owner (#277), without inventing global rows.
func operatorVariableRows(rows []api.OperatorVariable) []string {
	result := []string{}
	for _, row := range rows {
		result = append(result, fmt.Sprintf("%s [%s] observation=%s", row.Name, row.Scope, row.Resolution))
	}
	return result
}

func operatorVariableCopyRefusal(row api.OperatorVariable) string {
	if row.Resolution == "masked" {
		return "Copy refused: masked variable"
	}
	return "Copy refused: Core does not report an admitted public value"
}
