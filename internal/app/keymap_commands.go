package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
)

// commandForKey selects the callback while constructing the scope's registry.
// Execution never performs another common-path key dispatch.
func (m operatorModel) commandForKey(k string) func(*operatorModel) tea.Cmd {
	if m.palette != nil || m.helpOpen || m.discardQuitReview {
		return nil
	}
	if m.navigationLevel() == 3 {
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
		if k == "A" || k == "Z" {
			action := api.OperatorStartAll
			if k == "Z" {
				action = api.OperatorStopAll
			}
			return func(m *operatorModel) tea.Cmd { return m.openFleetShortcut(action) }
		}
		if k == "alt+c" {
			return (*operatorModel).cycleConfiguredProfile
		}
	}
	if m.navigationLevel() == 2 {
		if k == "L" {
			return func(m *operatorModel) tea.Cmd {
				origin := operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
				cmd := m.openServiceAction("lifecycle")
				m.reloadShortcutOrigin = &origin
				m.reloadShortcutPending = true
				m.pendingLifecycleAction = "service_reload"
				return cmd
			}
		}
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
	if m.journey == "config" && (k == "h" || m.configTab == 1 && (k == "r" || k == "enter" || k == "n")) {
		return func(m *operatorModel) tea.Cmd {
			msg := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(k)}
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
	case "r":
		return (*operatorModel).refreshScopedRead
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
	case "C", "c":
		return func(m *operatorModel) tea.Cmd {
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
	for index, binding := range m.fleetBindings() {
		if binding.ActionID == action {
			m.navigationEnter()
			m.row, m.scroll = index, index
			m.navigationItemID = m.navigationSelectedIdentity()
			m.navigationItem = fleetActionLabel(action, false)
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
