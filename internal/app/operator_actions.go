package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type operatorActionsRead struct {
	Lifecycle     api.OperatorLifecycleAvailability
	Declared      *api.OperatorActionForm
	DeclaredError error
}

func (m operatorModel) declaredActionOffset() int {
	count := 0
	if m.lifecycle != nil {
		count = len(m.lifecycle.Capabilities)
		if pinnedClientService(m.service) {
			count++
		}
	}
	return count
}
func (m operatorModel) selectedCombinedDeclaredAction() bool {
	return m.journey == "lifecycle" && m.actions != nil && m.row >= m.declaredActionOffset() && m.row-m.declaredActionOffset() < len(m.actions.Actions)
}
func (m operatorModel) declaredActionOwner() operatorModel {
	m.journey = "declared_actions"
	m.row -= m.declaredActionOffset()
	selections := make(map[string]operatorPageSelection, len(m.pageSelections)+1)
	for journey, selection := range m.pageSelections {
		selections[journey] = selection
	}
	m.pageSelections = selections
	m.acceptPageSelection(m.ticket())
	return m
}
func (m *operatorModel) beginCombinedDeclaredAction() tea.Cmd {
	owner := m.declaredActionOwner()
	command := owner.beginEdit()
	m.draft, m.errorText, m.editorFailures = owner.draft, owner.errorText, owner.editorFailures
	m.draft.ReadJourney = m.journey
	return command
}
