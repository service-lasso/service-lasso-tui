package app

import (
	"time"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// These labels reuse the action owner's admitted receipt. They never donate
// preview revisions or an execution grant to the Overview.
func (m operatorModel) workspaceActionState(action string) string {
	summary := m.workspaceSummary()
	if cached := m.cachedServiceActions(m.service, summary.Generation); cached != nil {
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
	if cached := m.actionAvailability; cached != nil && cached.Service == m.service && cached.Generation == summary.Generation && cached.Ticket.Connection == m.epoch && cached.Ticket.Binding == m.binding && !cached.At.IsZero() && !m.observationTime().Before(cached.At) && m.observationTime().Sub(cached.At) <= 2*time.Second && cached.Err != nil {
		return "Read failed · " + api.SafeError(cached.Err)
	}
	if m.actionAvailabilityPending {
		return "Availability loading"
	}
	if m.discovery != nil {
		if allowed, code := operatorCapabilityAdmission(m.discovery, action); !allowed {
			return api.OperatorMessage(code)
		}
	}
	return "Availability not reported"
}
