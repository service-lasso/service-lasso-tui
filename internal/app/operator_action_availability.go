package app

import (
	"context"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type operatorActionAvailability struct {
	Ticket              operatorTicket `json:"-"`
	Service, Generation string
	Sequence            uint64
	At                  time.Time
	Lifecycle           api.OperatorLifecycleAvailability `json:"-"`
	Removal             *api.OperatorRemovalForm          `json:"-"`
	RemovalError        error                             `json:"-"`
	Err                 error                             `json:"-"`
}

func (m operatorModel) focusedActionService() (string, string) {
	if m.navigationLevel() == 1 && m.journey == "overview" && m.stackServiceOpenAvailable() {
		selected := m.overviewServices()[m.row]
		return selected.ServiceID, selected.Generation
	}
	if m.navigationLevel() == 2 && m.service != "" && m.pageSelectionCurrent() {
		if header, ready := m.workspaceHeaderSummary(); ready {
			return m.service, header.Generation
		}
		if m.detail != nil && m.detail.Summary.ServiceID == m.service {
			return m.service, m.detail.Summary.Generation
		}
		if cached := m.actionAvailability; cached != nil && cached.Service == m.service && cached.Ticket.Connection == m.epoch && cached.Ticket.Binding == m.binding {
			return m.service, cached.Generation
		}
	}
	return "", ""
}
func (m *operatorModel) prefetchServiceActions() tea.Cmd {
	if m.discovery == nil || m.observationOverlay() || m.loading || m.navigationTaskOpen {
		return nil
	}
	service, generation := m.focusedActionService()
	admitted := false
	for _, capability := range m.discovery.Capabilities {
		for _, action := range []string{"service_start", "service_stop", "service_restart", "service_reload", "service_remove_retain_data"} {
			if capability.ID == action {
				admitted = true
				break
			}
		}
	}
	if !admitted {
		return nil
	}
	if service == "" || generation == "" || m.client == nil || m.ctx == nil || m.actionAvailabilityPending {
		return nil
	}
	if cached := m.actionAvailability; cached != nil && cached.Service == service && cached.Generation == generation && cached.Ticket.Connection == m.epoch && cached.Ticket.Binding == m.binding && !cached.At.IsZero() && !m.observationTime().Before(cached.At) && m.observationTime().Sub(cached.At) < 2*time.Second {
		return nil
	}
	if m.actionAvailabilityGate == nil {
		m.actionAvailabilityGate = make(chan struct{}, 1)
	}
	gate := m.actionAvailabilityGate
	m.actionAvailabilitySequence++
	sequence, ticket, client := m.actionAvailabilitySequence, m.ticket(), m.client
	ctx, cancel := context.WithCancel(m.ctx)
	m.actionAvailabilityCancel = cancel
	m.actionAvailabilityPending = true
	return func() tea.Msg {
		defer cancel()
		result := operatorActionAvailability{Ticket: ticket, Service: service, Generation: generation, Sequence: sequence}
		select {
		case gate <- struct{}{}:
			defer func() { <-gate }()
		case <-ctx.Done():
			result.Err = ctx.Err()
			return result
		}
		if result.Err = operatorSameContext(ctx, client, ticket.Binding); result.Err != nil {
			return result
		}
		result.Lifecycle, result.Err = client.OperatorLifecycleAvailability(ctx, service)
		if result.Err != nil {
			return result
		}
		if result.Lifecycle.ServiceID != service || result.Lifecycle.Generation != nil && *result.Lifecycle.Generation != generation || result.Lifecycle.Availability.Available && result.Lifecycle.Generation == nil {
			result.Err = &api.OperatorPublicError{Code: "binding_stale"}
			return result
		}
		removal, err := client.OperatorRemovalForm(ctx, service)
		result.RemovalError = err
		if err == nil {
			if removal.ServiceID != service {
				result.RemovalError = &api.OperatorPublicError{Code: "binding_stale"}
			} else {
				result.Removal = &removal
			}
		}
		result.Err = operatorSameContext(ctx, client, ticket.Binding)
		return result
	}
}
func (m *operatorModel) acceptActionAvailability(result operatorActionAvailability) tea.Cmd {
	if result.Sequence != m.actionAvailabilitySequence {
		return nil
	}
	m.actionAvailabilityPending = false
	service, generation := m.focusedActionService()
	if !m.current(result.Ticket) || service != result.Service || generation != result.Generation {
		return m.prefetchServiceActions()
	}
	result.At = m.observationTime()
	m.actionAvailability = &result
	return nil
}
func (m operatorModel) cachedServiceActions(service, generation string) *operatorActionAvailability {
	cached := m.actionAvailability
	if cached == nil || cached.Err != nil || cached.At.IsZero() || m.observationTime().Before(cached.At) || cached.Service != service || cached.Generation != generation || cached.Ticket.Connection != m.epoch || cached.Ticket.Binding != m.binding || m.observationTime().Sub(cached.At) > 2*time.Second {
		return nil
	}
	return cached
}
