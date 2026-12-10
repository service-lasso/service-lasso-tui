package app

import (
	"fmt"
	"strconv"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m *operatorModel) openFleetRow(row int) tea.Cmd {
	m.rememberJourneyPosition()
	m.invalidate()
	m.journey, m.focus, m.row = "fleet", 1, row
	return m.load(nil)
}

func fleetActionLabel(action string, autostart bool) string {
	switch action {
	case api.OperatorStartAll:
		return "Start all"
	case api.OperatorStopAll:
		return "Stop all"
	case api.OperatorReload:
		return "Reload runtime"
	case api.OperatorSetAutostart:
		if autostart {
			return "Automatic startup: on"
		}
		return "Automatic startup: off"
	default:
		return operatorText(action)
	}
}

// Only the rows that are both advertised by this Core and backed by a current
// startup value are selectable, so row indexes never drift from the draft.
func (m operatorModel) fleetBindings() []api.OperatorMutationBinding {
	if m.fleet == nil {
		return nil
	}
	bindings := make([]api.OperatorMutationBinding, 0, len(m.fleet.MutationBindings))
	for _, binding := range m.fleet.MutationBindings {
		switch binding.ActionID {
		case api.OperatorReload:
			if !m.fleet.Extended {
				continue
			}
		case api.OperatorSetAutostart:
			if !m.fleet.Extended || m.fleet.Startup == nil {
				continue
			}
		}
		bindings = append(bindings, binding)
	}
	return bindings
}

func (m *operatorModel) bindFleetDraft(d *operatorDraft) bool {
	if m.fleet == nil || !m.fleet.Availability.Available {
		return false
	}
	bindings := m.fleetBindings()
	if m.row < 0 || m.row >= len(bindings) {
		return false
	}
	binding := bindings[m.row]
	if !binding.Availability.Available || binding.ExpectedRevision == nil {
		return false
	}
	d.Service = ""
	d.Scope = api.OperatorRuntimeScope
	d.Action = binding.ActionID
	d.Expected = *binding.ExpectedRevision
	d.Generation = m.fleet.Generation
	d.ModelEpoch = m.fleet.ModelEpoch
	d.Autostart = nil
	if binding.ActionID == api.OperatorSetAutostart {
		if m.fleet.Startup == nil {
			return false
		}
		desired := !m.fleet.Startup.Autostart
		d.Autostart = &desired
	}
	return true
}

func (m *operatorModel) bindDoctorDraft(d *operatorDraft) bool {
	if m.recovery == nil || m.recoveryHistory.Stale || m.row != 0 || !m.recovery.Doctor.Availability.Available || m.recovery.Doctor.ExpectedRevision == nil {
		return false
	}
	d.Action = api.OperatorDoctor
	d.Definition = m.recovery.DefinitionRevision
	d.Expected = *m.recovery.Doctor.ExpectedRevision
	return true
}

func (m *operatorModel) appendRecovery(value api.OperatorRecovery, cursor *string) error {
	history := &m.recoveryHistory
	index := 0
	if cursor != nil {
		index = len(history.Rows)
	}
	if len(value.History.Rows)+index > 100 {
		history.Stale = true
		return &api.OperatorError{Stage: "response"}
	}

	// Core supplies an ordered sequence, with no row IDs. Multiple events
	// can have the same timestamp and projection. Cursor and snapshot
	// validation establish their positions without dropping those events.
	if err := history.append(value.History, cursor, func(api.OperatorRecoveryRow) string {
		index++
		return strconv.Itoa(index)
	}); err != nil {
		return err
	}
	value.History.Rows = nil
	m.recovery = &value
	return nil
}

func (m operatorModel) fleetRows() []string {
	if m.fleet == nil {
		return nil
	}
	var rows []string
	for _, action := range m.fleetBindings() {
		autostart := false
		if action.ActionID == api.OperatorSetAutostart && m.fleet.Startup != nil {
			autostart = m.fleet.Startup.Autostart
		}
		rows = append(rows, fleetActionLabel(action.ActionID, autostart)+" · "+operatorReason(action.Availability))
	}
	return rows
}

func (m operatorModel) recoveryRows() []string {
	if m.recovery == nil {
		return nil
	}
	status := operatorReason(m.recovery.Doctor.Availability)
	if m.recoveryHistory.Stale {
		status = "refresh required"
	}
	rows := []string{"Run doctor · " + status}
	if m.recoveryHistory.Stale {
		rows = append(rows, "Recovery history is stale.")
	}
	if m.recoveryHistory.Truncated {
		rows = append(rows, "Core reported a truncated recovery history.")
	}
	if len(m.recoveryHistory.Rows) == 0 {
		return append(rows, "No recovery events reported.")
	}
	for _, event := range m.recoveryHistory.Rows {
		row := fmt.Sprintf("%s %s · %s", event.At, event.Kind, event.Status)
		if event.Phase != nil {
			row += " · " + *event.Phase
		}
		if event.StepCount > 0 {
			row += fmt.Sprintf(" · %d steps, %d failed", event.StepCount, event.FailedSteps)
		}
		if event.Blocked {
			row += " · blocked"
		}
		rows = append(rows, row)
	}
	return rows
}

// Refresh fleet/recovery projections only if their original scope is still
// selected. Durable operation state comes exclusively from the readback.
func (m *operatorModel) refreshFleetOrRecovery(op api.OperatorOperation) tea.Cmd {
	if op.Scope == api.OperatorRuntimeScope && m.journey == "fleet" ||
		op.ActionID == api.OperatorDoctor && m.journey == "recovery" && m.service == op.ServiceID {
		return m.load(nil)
	}
	return nil
}
