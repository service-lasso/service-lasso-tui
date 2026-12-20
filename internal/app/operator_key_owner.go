package app

import (
	tea "github.com/charmbracelet/bubbletea"
)

func (m operatorModel) runOwnedKey(msg tea.KeyMsg) (tea.Model, tea.Cmd) {
	if m.terminal != nil && m.terminal.inputEnabled && !m.helpOpen && m.palette == nil {
		command := m.handleTerminalKey(msg)
		return m, command
	}
	if m.discardQuitReview {
		m.discardQuitReview = false
		if !msg.Alt && !msg.Paste && (msg.String() == "y" || msg.Type == tea.KeyCtrlC) {
			m.stopLogFollow()
			m.invalidate()
			return m, tea.Quit
		}
		return m, nil
	}

	if m.helpOpen {
		switch msg.String() {
		case "esc", "?":
			m.helpOpen = false
		case "ctrl+c":
			m.invalidate()
			return m, tea.Quit
		}
		return m, nil
	}
	if m.palette != nil {
		cmd := m.paletteKey(msg)
		return m, cmd
	}

	if m.cancelReviewID != "" {
		switch msg.String() {
		case "esc":
			m.cancelReviewID = ""
		case "y":
			id := m.cancelReviewID
			m.cancelReviewID = ""
			if m.canReviewCancellation() && m.operation.Operation.OperationID == id {
				cmd := m.cancelOperation()
				return m, cmd
			}
			m.warning = "The selected operation is no longer available for cancellation."
		case "ctrl+c":
			m.invalidate()
			return m, tea.Quit
		}
		return m, nil
	}
	if m.terminal != nil {
		command := m.handleTerminalKey(msg)
		return m, command
	}
	if msg.Type == tea.KeyEsc {
		m.declineFleetRestart()
	}
	if m.logViewer.Active {
		return m, m.logViewerKey(msg)
	}
	if msg.Type == tea.KeyEsc && m.navigationEscapeOwnedTask() {
		return m, nil
	}
	if m.navigationLevel() == 3 && msg.Type == tea.KeyEnter && !m.bindingAllowed("enter") {
		return m, nil
	}
	if m.pinnedRelease != nil {
		return m.pinnedReleaseKey(msg)
	}
	if m.catalogInstall != nil && !m.navigationTasksRetired {
		return m, m.catalogInstallKey(msg)
	}
	if m.registerForm != nil && !m.navigationTasksRetired {
		return m, m.registerKey(msg)
	}
	if m.consumeQuotedPayloadKey(msg) {
		return m, nil
	}
	if msg.String() == "ctrl+c" {
		m.stopLogFollow()
		m.invalidate()
		return m, tea.Quit
	}
	if m.logSearchDraft != nil {
		cmd := m.logSearchKey(msg)
		return m, cmd
	}
	// A dispatched request without an admitted response retains its original
	// draft as read-only custody while ordinary read navigation stays usable.
	if !m.draft.Sent && !m.draft.Retired && (m.draft.Dirty || m.draft.Preview != nil) {
		cmd := m.editKey(msg)
		return m, cmd
	}

	if m.declaredReadReview {
		if !m.declaredInspectionCurrent() {
			m.declaredReadReview = false
			return m, nil
		}
		switch msg.String() {
		case "alt+pgdown":
			m.moveDeclaredInspection(true)
		case "alt+pgup":
			m.moveDeclaredInspection(false)
		case "down":
			m.declaredReadOffset++
			if rows := m.declaredInspectionRows(); m.declaredReadOffset >= len(rows) {
				m.declaredReadOffset = len(rows) - 1
			}
		case "up":
			if m.declaredReadOffset > 0 {
				m.declaredReadOffset--
			}
		case "alt+home", "esc":
			m.declaredReadReview = false
		case "r":
			m.invalidate()
			cmd := m.load(nil)
			refresh := m.refreshTerminalState(true)
			return m, tea.Batch(cmd, refresh)
		case "q":
			m.invalidate()
			return m, tea.Quit
		}
		return m, nil
	}
	if cmd, handled := m.configHistoryKeyScoped(msg); handled {
		return m, cmd
	}
	return m, nil
}
