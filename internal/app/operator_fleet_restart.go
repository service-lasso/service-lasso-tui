package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Each stage owns an independent Core preview and confirmation. This state only
// remembers the operator's sequence intent; it cannot authorize an execute.
type operatorFleetRestart struct {
	Epoch         uint64
	Binding       api.OperatorContext
	StopID        string
	StartID       string
	AwaitingStart bool
	Readback      bool
	StopSucceeded bool
}

func (m operatorModel) fleetRestartReady() bool {
	sequence := m.fleetRestart
	return sequence != nil && !sequence.AwaitingStart && sequence.Epoch == m.epoch && sequence.Binding == m.binding && sequence.StopID != "" && sequence.Readback && m.journey == "fleet" && m.operation != nil && m.operation.Operation.OperationID == sequence.StopID && m.operation.Operation.ActionID == api.OperatorStopAll && m.operation.Operation.Status == "succeeded" && m.operation.Operation.CanClear() && !m.loading
}
func (m *operatorModel) advanceFleetRestart() tea.Cmd {
	if !m.fleetRestartReady() {
		return nil
	}
	sequence := m.fleetRestart
	m.clearSettledOperation()
	if m.operation != nil {
		return nil
	}
	next := *sequence
	m.draft = operatorDraft{}
	m.invalidate()
	next.AwaitingStart = true
	m.fleetRestart = &next
	m.navigationTaskOpen = true
	m.fleetShortcutAction = api.OperatorStartAll
	m.warning = "Restart all · Stop all succeeded. Loading a fresh Start all preview."
	return m.load(nil)
}
func (m *operatorModel) prepareFleetRestartStart() tea.Cmd {
	sequence := m.fleetRestart
	if sequence == nil || sequence.StartID != "" || !sequence.AwaitingStart || sequence.Epoch != m.epoch || sequence.Binding != m.binding || m.journey != "fleet" {
		return nil
	}
	for index, binding := range m.fleetBindings() {
		if binding.ActionID == api.OperatorStartAll {
			m.row, m.scroll = index, index
			m.navigationItemID = m.navigationSelectedIdentity()
			m.navigationItem = "Restart all · Start all"
			m.beginEdit()
			if m.draft.Dirty && m.draft.Action == api.OperatorStartAll {
				m.warning = "Restart all · Stop all succeeded. Confirm Start all separately."
				return m.previewDraft()
			}
			m.warning = "Restart all partially complete · Stop all succeeded; Start all unavailable · " + operatorReason(binding.Availability)
			return nil
		}
	}
	m.warning = "Restart all partially complete · Stop all succeeded; Core did not advertise Start all."
	return nil
}

func (m *operatorModel) recordFleetRestartSubmission(operation api.OperatorOperation) {
	sequence := m.fleetRestart
	if sequence == nil || sequence.Epoch != m.epoch || sequence.Binding != m.binding {
		return
	}
	next := *sequence
	if !next.AwaitingStart && operation.ActionID == api.OperatorStopAll {
		next.StopID = operation.OperationID
	}
	if next.AwaitingStart && operation.ActionID == api.OperatorStartAll {
		next.StartID = operation.OperationID
	}
	m.fleetRestart = &next
}
func (m *operatorModel) recordFleetRestartReadback(operation api.OperatorOperation) {
	sequence := m.fleetRestart
	if sequence == nil || sequence.Epoch != m.epoch || sequence.Binding != m.binding || !operation.CanClear() {
		return
	}
	next := *sequence
	if operation.OperationID == next.StopID {
		next.Readback = true
		next.StopSucceeded = operation.Status == "succeeded"
		if operation.Status == "succeeded" {
			m.warning = "Restart all · Stop all succeeded. Enter reviews a fresh Start all preview."
		} else {
			m.warning = "Restart all halted · Stop all " + operation.Status + ". Review the durable result."
		}
	}
	if operation.OperationID == next.StartID {
		if operation.Status == "succeeded" {
			m.warning = "Restart all completed · Stop all and Start all succeeded."
		} else {
			m.warning = "Restart all partially complete · Stop all succeeded; Start all " + operation.Status + "."
		}
		m.fleetRestart = nil
		return
	}
	m.fleetRestart = &next
}
func (m operatorModel) fleetRestartStartDispatched() bool {
	sequence := m.fleetRestart
	if sequence == nil {
		return false
	}
	if sequence.StartID != "" {
		return true
	}
	ticket := m.draft.MutationTicket
	return sequence.AwaitingStart && m.draft.Sent && m.draft.Scope == api.OperatorRuntimeScope && m.draft.Action == api.OperatorStartAll && m.draft.Context == sequence.Binding && ticket != nil && ticket.Connection == sequence.Epoch && ticket.Binding == sequence.Binding
}
func (m *operatorModel) declineFleetRestart() {
	if m.fleetRestartStartDispatched() {
		return
	}
	if m.fleetRestart != nil && (m.fleetRestart.AwaitingStart || m.fleetRestart.StopSucceeded) {
		m.warning = "Restart all partially complete · Stop all succeeded. Sequence cancelled."
	}
	m.fleetRestart = nil
}
