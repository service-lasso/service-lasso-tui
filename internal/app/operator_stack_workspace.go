package app

import (
	"fmt"

	tea "github.com/charmbracelet/bubbletea"
)

func (m operatorModel) stackWorkspaceAvailable() bool {
	return m.journey == "overview" && m.navigationLevel() == 1 && m.focus == 1 && !m.loading && m.pageSelectionCurrent()
}
func (m *operatorModel) cycleStackPane(direction int) tea.Cmd {
	if !m.stackWorkspaceAvailable() {
		return nil
	}
	m.stackPane = (m.stackPane + direction + 3) % 3
	m.stackPaneScroll = 0
	m.stackLogsDock = m.stackPane == 2
	if m.stackLogsDock {
		ticket, service := m.ticket(), m.workspaceService()
		return func() tea.Msg { return operatorWorkspaceTick{Ticket: ticket, Service: service} }
	}
	return nil
}
func (m *operatorModel) zoomStackPane() tea.Cmd {
	if m.stackWorkspaceAvailable() {
		m.stackZoom = !m.stackZoom
	}
	return nil
}
func (m operatorModel) stackDockRows(width, height int) []string {
	title := "Logs"
	if service := m.workspaceService(); service != "" {
		title += " · " + operatorText(service)
	}
	if m.stackPane == 2 {
		title += " · focused"
	}
	return overviewPanel(title, m.workspaceLogRows(), width, max(2, height))
}
func (m operatorModel) stackPaneLabel() string {
	names := []string{"Services", "Inspector", "Logs"}
	name := names[max(0, min(2, m.stackPane))]
	if m.stackZoom {
		return fmt.Sprintf("%s · zoomed", name)
	}
	return name
}

func (m *operatorModel) moveStackPane(delta int) tea.Cmd {
	if m.stackWorkspaceAvailable() && m.stackPane != 0 {
		m.stackPaneScroll = max(0, min(40, m.stackPaneScroll+delta))
	}
	return nil
}

func (m operatorModel) stackFocusStatus() string {
	if m.stackPane == 0 && !m.stackZoom {
		return ""
	}
	return " · " + m.stackPaneLabel()
}
