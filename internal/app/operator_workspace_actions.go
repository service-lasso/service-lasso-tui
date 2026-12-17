package app

import (
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// These labels reuse the action owner's admitted receipt. They never donate
// preview revisions or an execution grant to the Overview.
func workspaceActionFromAvailability(action string, cached *operatorActionAvailability) string {
	if action == "service_remove_retain_data" {
		if cached.Removal != nil {
			return operatorReason(cached.Removal.Availability)
		}
		if cached.RemovalError != nil {
			return "Read failed · " + api.SafeError(cached.RemovalError)
		}
		return "Removal not reported by Core"
	}
	if !cached.Lifecycle.Availability.Available {
		return operatorReason(cached.Lifecycle.Availability)
	}
	for _, capability := range cached.Lifecycle.Capabilities {
		if capability.ID == action {
			return operatorReason(capability.Availability)
		}
	}
	return "Action not advertised by Core"
}

func (m operatorModel) workspaceActionState(action string) string {
	summary := m.workspaceSummary()
	if cached := m.cachedServiceActions(m.service, summary.Generation); cached != nil {
		return workspaceActionFromAvailability(action, cached)
	}
	if cached := m.actionAvailability; cached != nil && cached.Service == m.service && cached.Generation == summary.Generation && cached.Ticket.Connection == m.epoch && cached.Ticket.Binding == m.binding {
		if cached.Err != nil {
			return "Read failed · " + api.SafeError(cached.Err)
		}
		return workspaceActionFromAvailability(action, cached)
	}
	if m.actionAvailabilityPending {
		return ""
	}
	return "Availability not reported"
}
