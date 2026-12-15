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
	if m.deferNavigationKey(msg) {
		return m, nil
	}
	if cmd, handled := m.runNavigationBinding(msg); handled {
		return m, cmd
	}
	if cmd, handled := m.configHistoryKeyScoped(msg); handled {
		return m, cmd
	}

	switch msg.String() {
	case " ":
		if m.journey == "overview" && m.focus == 1 && m.operation == nil {
			m.overviewPaused = !m.overviewPaused
		}
	case "/":
		if m.journey == "logs" && m.focus == 1 && !m.loading {
			m.logSearchDraft = &operatorDraft{Selector: "Search logs", Text: m.logSearch, Cursor: len(m.logSearch)}
		}
	case "alt+pgdown":
		m.moveDeclaredInspection(true)
	case "alt+pgup":
		m.moveDeclaredInspection(false)
	case "q":
		m.stopLogFollow()
		m.invalidate()
		return m, tea.Quit
	case "up", "k", "down", "j", "pgup", "pgdown", "home", "end":
		m.moveNavigationRow(msg.String())
	case "enter":
		if m.focus == 0 {
			if m.row >= 0 && m.row < len(operatorViews) && (m.service != "" || !operatorJourneyNeedsService(operatorViews[m.row])) {
				journey := operatorViews[m.row]
				m.stopLogFollow()
				m.invalidate()
				m.journey = journey
				m.focus = 1
				m.restoreJourneyPosition()
				cmd := m.load(nil)
				return m, cmd
			}
			return m, nil
		}
		if m.journey == "overview" && m.pageSelectionCurrent() && m.row >= 0 && m.row < len(m.overviewServices()) {
			cmd := m.openStackService("detail")
			return m, cmd
		}
		if m.journey == "catalog" {
			return m, m.beginCatalogInstall()
		}
		if m.journey == "register" {
			return m, m.beginRegister()
		}
		if m.journey == "instances" {
			return m, m.selectInstance()
		}
		cmd := m.beginEdit()
		return m, cmd
	case "t":
		command := m.beginTerminalView()
		return m, command
	case "r":
		return m, m.refreshScopedRead()
	case "F":
		if m.journey == "overview" && m.focus == 1 {
			m.favoritesOnly = !m.favoritesOnly
			m.row = 0
			m.scroll = 0
		}
	case "f":
		if m.cycleFilter() {
			cmd := m.load(nil)
			return m, cmd
		}
	case "n":
		m.stopLogFollow()
		if !m.loading {
			if cursor := m.nextCursor(); cursor != nil {
				cmd := m.load(cursor)
				return m, cmd
			}
		}
	case "w":
		if m.journey == "logs" && m.focus == 1 && m.service != "" {
			cmd := m.toggleLogFollow()
			return m, cmd
		}
	case "e":
		if m.focus == 1 && !(m.journey == "config" && m.configTab == 1) {
			cmd := m.beginEdit()
			return m, cmd
		}
	case "c", "C":
		if m.canReviewCancellation() {
			m.cancelReviewID = m.operation.Operation.OperationID
		}
	case "x":
		if !m.mutationBlocked() && m.operation != nil && m.operation.Operation.CanClear() && !m.legacyRecord {
			if err := clearOperator(m.store, m.saved, m.operation.Operation); err != nil {
				m.storageWarning(err)
			} else {
				m.saved = nil
				m.operation = nil
				m.terminalRefreshSequence++
				m.terminalRefreshInFlight = false
				m.terminalRefreshID = ""
				m.terminalRefreshWarning = ""
				m.terminalDetail = nil /* The original read closure finishes normally; its retired reply cannot publish after deliberate clear. */
			}
		}
	}
	return m, nil
}
