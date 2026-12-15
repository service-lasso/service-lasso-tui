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
	AwaitingStart bool
	Readback      bool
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
	if sequence == nil || !sequence.AwaitingStart || sequence.Epoch != m.epoch || sequence.Binding != m.binding || m.journey != "fleet" {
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
