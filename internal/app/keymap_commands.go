package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"time"
)

// commandForKey selects the callback while constructing the scope's registry.
// Execution never performs another common-path key dispatch.
func (m operatorModel) commandForKey(k string) func(*operatorModel) tea.Cmd {
	if m.palette != nil || m.helpOpen || m.discardQuitReview {
		return nil
	}
	if m.railFocused && m.navigationLevel() == 1 {
		switch k {
		case "up", "k", "down", "j", "home", "end":
			key := k
			return func(m *operatorModel) tea.Cmd { m.moveL1RailCursor(key); return nil }
		case "left":
			return func(m *operatorModel) tea.Cmd { return m.l1RailLeft() }
		case "right":
			return func(m *operatorModel) tea.Cmd { return m.l1RailRight() }
		case "enter":
			return func(m *operatorModel) tea.Cmd { return m.l1RailOpen() }
		case "esc":
			return func(m *operatorModel) tea.Cmd { m.railFocused = false; return nil }
		}
	}
	if m.railFocused && m.navigationLevel() == 2 && m.service != "" {
		switch k {
		case "up", "down", "j", "home", "end":
			key := k
			return func(m *operatorModel) tea.Cmd { m.moveL2RailCursor(key); return nil }
		case "left":
			return func(m *operatorModel) tea.Cmd { return m.l2RailLeft() }
		case "right":
			return func(m *operatorModel) tea.Cmd { return m.l2RailOpen("right") }
		case "enter":
			return func(m *operatorModel) tea.Cmd { return m.l2RailOpen("enter") }
		case "esc":
			return func(m *operatorModel) tea.Cmd { m.railFocused = false; return m.navigationBack() }
		}
	}
	if (m.navigationLevel() == 1 || m.navigationLevel() == 2) && (k == "tab" || k == "shift+tab") {
		direction := 1
		if k == "shift+tab" {
			direction = -1
		}
		return func(m *operatorModel) tea.Cmd { return m.cyclePanelFocus(direction) }
	}
	if k == "/" && m.listFilterEligible() {
		return (*operatorModel).beginListFilter
	}
	if m.journey == "config" && m.configTab == 0 && !m.railFocused {
		if k == "ctrl+s" {
			return (*operatorModel).reviewConfigChanges
		}
		if m.navigationLevel() == 2 && k == "E" {
			return (*operatorModel).beginConfigExternal
		}
		if m.navigationLevel() == 3 && m.draft.Action == "config_patch" && m.draft.Preview == nil && k == "alt+enter" {
			return (*operatorModel).stageConfigAndReturn
		}
	}
	if m.navigationLevel() == 2 && m.journey == "logs" && k == "enter" {
		return (*operatorModel).enterLogViewer
	}
	if m.navigationLevel() == 3 {
		if k == "enter" && m.fleetRestartReady() {
			return (*operatorModel).advanceFleetRestart
		}
		if k == "B" && m.journey == "config" && m.configTab == 1 && m.configHistory.Diff != nil {
			return func(m *operatorModel) tea.Cmd {
				cmd, _ := m.configHistoryKeyScoped(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("r")})
				return cmd
			}
		}
		if k == "esc" {

			if m.reloadShortcutPending || m.reloadShortcutOrigin != nil && m.navigationRetainedStatus() {
				return (*operatorModel).restoreReloadShortcut
			}
			if m.navigationInspection != "" {
				return func(m *operatorModel) tea.Cmd {
					m.navigationInspection = ""
					m.navigationInspectionAction = ""
					m.navigationTaskOpen = false
					return nil
				}
			}
			if m.navigationRetainedStatus() {
				return (*operatorModel).closeRetainedTask
			}
		}
		if m.navigationInspection != "" && k == "enter" {
			return func(m *operatorModel) tea.Cmd {
				m.navigationInspection = ""
				m.navigationInspectionAction = ""
				m.navigationTaskOpen = false
				return m.selectInstance()
			}
		}
		if m.navigationRetainedStatus() && k == "r" {
			return (*operatorModel).refreshScopedRead
		}
		if !m.navigationRetainedStatus() {
			return nil
		}
	}
	if k == "f5" || k == "ctrl+r" {
		return (*operatorModel).refreshScopedRead
	}
	if m.navigationLevel() == 1 {
		if len(k) == 1 && k[0] >= '1' && k[0] <= '6' {
			journey := operatorRoots[int(k[0]-'1')]
			return func(m *operatorModel) tea.Cmd { return m.navigationGo(journey, true) }
		}
		if k == "left" || k == "right" {
			direction := 1
			if k == "left" {
				direction = -1
			}
			return func(m *operatorModel) tea.Cmd {
				index := (operatorRoot(m.journey) + len(operatorRoots) + direction) % len(operatorRoots)
				return m.navigationGo(operatorRoots[index], true)
			}
		}
		if k == "[" || k == "]" {
			direction := 1
			if k == "[" {
				direction = -1
			}
			return func(m *operatorModel) tea.Cmd {
				sections := m.navigationPeers()
				if len(sections) < 2 {
					return nil
				}
				index := 0
				for i, section := range sections {
					if m.navigationSectionCurrent(section) {
						index = i
					}
				}
				return m.navigationGo(sections[(index+len(sections)+direction)%len(sections)].Journey, true)
			}
		}
		if action := fleetShortcutForKey(k); action != "" {
			return func(m *operatorModel) tea.Cmd { return m.openFleetShortcut(action) }
		}
		if k == "alt+c" {
			return (*operatorModel).cycleConfiguredProfile
		}
	}
	if action := serviceActionForKey(k); action != "" && (m.journey == "overview" && m.navigationLevel() == 1 || m.service != "" && m.navigationLevel() == 2) {
		return func(m *operatorModel) tea.Cmd { return m.openServiceShortcut(action) }
	}
	if k == "*" {
		return (*operatorModel).toggleFavorite
	}
	if action := activityActionForKey(m.journey, k); action != "" && m.service == "" && m.navigationLevel() < 3 {
		return func(m *operatorModel) tea.Cmd { return m.openActivityShortcut(action) }
	}
	if m.stackWorkspaceAvailable() && !m.railFocused && k == "z" {
		return (*operatorModel).zoomStackPane
	}
	if m.navigationLevel() == 2 && m.journey == "variables" && k == "y" {
		return func(m *operatorModel) tea.Cmd {
			m.variableCopyNotice = "Copy refused: no admitted public variable value"
			if m.pageSelectionCurrent() && !m.loading && !m.variables.Stale && !m.pageSelectionExpired(time.Now()) && !m.observationDisplayBlocked() && m.row >= 0 && m.row < len(m.variables.Rows) {
				m.variableCopyNotice = operatorVariableCopyRefusal(m.variables.Rows[m.row])
			}
			return nil
		}
	}
	if m.navigationLevel() == 2 {

		if k == "esc" {
			if m.reloadShortcutOrigin != nil {
				return (*operatorModel).restoreReloadShortcut
			}
			return (*operatorModel).navigationBack
		}
		if k == "left" || k == "right" {
			direction := 1
			if k == "left" {
				direction = -1
			}
			return func(m *operatorModel) tea.Cmd {
				sections := m.navigationSections()
				if len(sections) < 2 {
					return nil
				}
				index := 0
				for i, section := range sections {
					if m.navigationSectionCurrent(section) {
						index = i
					}
				}
				next := sections[(index+len(sections)+direction)%len(sections)]
				m.navigationSectionMode(next)
				return m.navigationGo(next.Journey, false)
			}
		}
		for _, section := range m.navigationSections() {
			if k == section.Key {
				section := section
				return func(m *operatorModel) tea.Cmd {
					m.navigationSectionMode(section)
					return m.navigationGo(section.Journey, false)
				}
			}
		}
	}
	if m.journey == "config" && (m.configTab == 1 && (k == "B" || k == "enter" || k == "n")) {
		return func(m *operatorModel) tea.Cmd {
			ownerKey := k
			if k == "B" {
				ownerKey = "r"
			}
			msg := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(ownerKey)}
			if k == "enter" {
				msg = tea.KeyMsg{Type: tea.KeyEnter}
			}
			cmd, _ := m.configHistoryKeyScoped(msg)
			return cmd
		}
	}
	switch k {
	case "up", "down", "j", "k", "home", "end", "pgup", "pgdown":
		return func(m *operatorModel) tea.Cmd { m.moveNavigationRow(k); return nil }
	case "enter":
		return (*operatorModel).openNavigationItem
	case " ":
		return func(m *operatorModel) tea.Cmd { m.overviewPaused = !m.overviewPaused; return nil }
	case "F":
		return func(m *operatorModel) tea.Cmd { m.favoritesOnly = !m.favoritesOnly; m.row, m.scroll = 0, 0; return nil }
	case "f":
		return func(m *operatorModel) tea.Cmd {
			if m.cycleFilter() {
				return m.load(nil)
			}
			return nil
		}
	case "n":
		return func(m *operatorModel) tea.Cmd {
			m.stopLogFollow()
			if !m.loading {
				if cursor := m.nextCursor(); cursor != nil {
					return m.load(cursor)
				}
			}
			return nil
		}
	case "w":
		return (*operatorModel).toggleLogFollow
	case "e":
		return (*operatorModel).beginEdit
	case "/":
		return func(m *operatorModel) tea.Cmd {
			m.logSearchDraft = &operatorDraft{Selector: "Search logs", Text: m.logSearch, Cursor: len(m.logSearch)}
			return nil
		}
	case "C":
		return func(m *operatorModel) tea.Cmd {
			if m.navigationLevel() == 1 && m.journey == "overview" && m.canReviewCancellation() {
				id := m.operation.Operation.OperationID
				command := m.openStackService("lifecycle")
				if m.service != "" {
					m.cancelShortcutID = id
					m.navigationItem = "Cancel running operation"
				}
				return command
			}
			if m.canReviewCancellation() {
				m.cancelReviewID = m.operation.Operation.OperationID
			}
			return nil
		}
	case "x":
		return (*operatorModel).clearSettledOperation
	case "alt+pgdown":
		return func(m *operatorModel) tea.Cmd { m.moveDeclaredInspection(true); return nil }
	case "alt+pgup":
		return func(m *operatorModel) tea.Cmd { m.moveDeclaredInspection(false); return nil }
	}
	return func(*operatorModel) tea.Cmd { return nil }
}
func (m *operatorModel) closeRetainedTask() tea.Cmd {
	m.declineFleetRestart()
	if m.reloadShortcutOrigin != nil {
		return m.restoreReloadShortcut()
	}
	m.navigationTaskOpen = false
	if origin := m.navigationTaskOrigin; origin != nil && origin.Journey == m.journey && origin.Service == m.service {
		m.row, m.scroll, m.detailTab, m.configTab = origin.Row, origin.Scroll, origin.DetailTab, origin.ConfigTab
	}
	m.navigationTaskOrigin = nil
	if !m.loading && m.pageSelectionCurrent() {
		m.clampJourneyPosition()
	}
	return nil
}
func (m *operatorModel) openFleetShortcut(action string) tea.Cmd {
	if m.fleetRestartStartDispatched() {
		return nil
	}
	m.declineFleetRestart()
	if action == "restart_all" {
		m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding}
		action = api.OperatorStopAll
	}

	for index, binding := range m.fleetBindings() {
		if binding.ActionID == action {
			m.navigationEnter()
			m.row, m.scroll = index, index
			m.navigationItemID = m.navigationSelectedIdentity()
			m.navigationItem = fleetActionLabel(action, false)
			if m.fleetRestart != nil {
				m.navigationItem = "Restart all · Stop all"
			}
			m.fleetShortcutAction = action
			return nil
		}
	}
	m.warning = "Runtime action unavailable in current Core response."
	return nil
}
func (m *operatorModel) openNavigationItem() tea.Cmd {
	level := m.navigationLevel()
	if level == 1 {
		if m.journey == "graph" {
			return m.openGraphService()
		}
		if m.journey == "overview" {
			return m.openStackService("detail")
		}
		if !m.pageSelectionCurrent() || m.loading || m.row < 0 || m.row >= m.rowCount() {
			return nil
		}
		rows := m.rowLines()
		if m.row >= len(rows) {
			return nil
		}
		identity := m.navigationSelectedIdentity()
		m.navigationEnter()
		m.navigationItemID = identity
		m.navigationItem = rows[m.row]
		return nil
	}
	if m.navigationTasksRetired && !m.navigationRetainedTaskPending() {
		m.catalogInstall = nil
		m.registerForm = nil
		m.configHistory.Restore = nil
		m.configHistory.Diff = nil
		m.navigationTasksRetired = false
	}
	if m.navigationItemID != "" && m.navigationItemID != m.navigationSelectedIdentity() {
		m.warning = "Selected item changed. Escape and select it again."
		return nil
	}
	if !m.pageSelectionCurrent() || m.formReadFailed() || m.loading {
		return nil
	}
	if m.journey == "fleet" && m.fleetShortcutAction != "" {
		bindings := m.fleetBindings()
		if m.row < 0 || m.row >= len(bindings) || bindings[m.row].ActionID != m.fleetShortcutAction {
			m.warning = "Selected runtime action changed. Escape and select it again."
			return nil
		}
		m.beginEdit()
		if m.draft.Dirty && m.draft.Action == m.fleetShortcutAction {
			return m.previewDraft()
		}
		return nil
	}
	if m.cancelShortcutID != "" {
		if m.canReviewCancellation() && m.operation.Operation.OperationID == m.cancelShortcutID {
			m.cancelReviewID = m.cancelShortcutID
		}
		return nil
	}
	if m.serviceShortcutAction != "" {
		return m.beginServiceShortcut()
	}
	if m.activityShortcutAction != "" {
		return m.beginActivityShortcut()
	}
	if m.journey == "detail" && m.detailTab == 3 {
		return m.beginTerminalView()
	}
	switch m.journey {
	case "catalog":
		return m.beginCatalogInstall()
	case "register":
		return m.beginRegister()
	case "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
		return m.beginEdit()
	}
	rows := m.rowLines()
	if m.journey == "instances" && m.row >= 0 && m.row < len(m.instances.Rows) {
		rows = make([]string, len(m.instances.Rows))
		for i, item := range m.instances.Rows {
			rows[i] = strings.Join(operatorInstancesRows([]api.OperatorInstanceRow{item}, m.connections), "\n")
		}
	}
	if m.row < 0 || m.row >= len(rows) {
		return nil
	}
	m.navigationInspection = rows[m.row]
	if m.navigationInspection == "" {
		m.navigationInspection = operatorViewLabel(m.journey) + " observation"
	}
	if m.journey == "instances" {
		m.navigationInspectionAction = "instance"
	}
	return nil
}
func (m *operatorModel) clearSettledOperation() tea.Cmd {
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
			m.terminalDetail = nil
		}
	}
	return nil
}
