package app

import (
	"fmt"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Navigation frames retain presentation selection only, never read admission.
type operatorNavigationFrame struct {
	Journey, Service                  string
	Row, Scroll, DetailTab, ConfigTab int
}

var operatorRoots = []string{"overview", "fleet", "inbox", "catalog", "security", "instances"}
var operatorRootLabels = []string{"Stack", "Fleet", "Activity", "Catalog", "Admin", "Instances"}

type operatorSection struct{ Key, Label, Journey string }

var operatorServiceSections = []operatorSection{
	{"o", "Overview", "detail"}, {"B", "Dependencies", "detail"}, {"t", "Terminal", "detail"}, {"a", "Actions", "lifecycle"}, {"l", "Logs", "logs"}, {"c", "Config", "config"}, {"s", "Setup", "setup"}, {"u", "Updates", "updates"}, {"m", "Metadata", "metadata"}, {"R", "Recovery", "recovery"}, {"d", "Remove", "removal"}, {"D", "Declared actions", "declared_actions"}, {"v", "Variables", "variables"}, {"p", "Endpoints", "endpoints"}, {"I", "History", "history"}, {"H", "Health", "health_history"},
}

func operatorRoot(journey string) int {
	switch journey {
	case "fleet":
		return 1
	case "inbox", "queue", "audit":
		return 2
	case "catalog":
		return 3
	case "instances":
		return 5
	}
	if operatorAdminJourney(journey) {
		return 4
	}
	return 0
}
func (m operatorModel) navigationTask() bool {
	return m.reloadShortcutPending || m.navigationInspection != "" || m.terminal != nil || m.pinnedRelease != nil || m.catalogInstall != nil && !m.navigationTasksRetired || m.registerForm != nil && !m.navigationTasksRetired || m.logSearchDraft != nil || m.cancelReviewID != "" || m.declaredReadReview || m.configHistory.Restore != nil && !m.navigationTasksRetired || m.configHistory.Diff != nil && !m.navigationTasksRetired || !m.draft.Sent && !m.draft.Retired && (m.draft.Dirty || m.draft.Preview != nil)
}
func (m operatorModel) navigationLevel() int {
	if m.navigationTask() || m.navigationTaskOpen {
		return 3
	}
	if m.navigationParent != nil || m.service != "" && m.journey != "overview" {
		return 2
	}
	return 1
}
func (m operatorModel) navigationSections() []operatorSection {
	if m.service != "" {
		return operatorServiceSections
	}
	switch operatorRoot(m.journey) {
	case 2:
		if m.navigationLevel() != 1 {
			break
		}
		return []operatorSection{{"i", "Inbox", "inbox"}, {"Q", "Queue", "queue"}, {"a", "Audit", "audit"}}
	case 4:
		if m.navigationLevel() != 1 {
			break
		}
		return []operatorSection{{"s", "Security", "security"}, {"m", "MCP", "mcp"}, {"N", "Network", "network"}, {"i", "Installed", "installed"}, {"R", "Routes", "routes"}, {"t", "Telemetry", "telemetry"}, {"b", "Secrets broker", "secrets_broker"}, {"g", "Register", "register"}}
	}
	if m.journey == "" {
		return []operatorSection{{"o", "Stack", "overview"}}
	}
	return []operatorSection{{"o", operatorViewLabel(m.journey), m.journey}}
}
func (m operatorModel) navigationBreadcrumb() string {
	root := operatorRoot(m.journey)
	text := fmt.Sprintf("L%d · %s", m.navigationLevel(), operatorRootLabels[root])
	if m.navigationLevel() == 1 && len(m.navigationPeers()) > 1 {
		text += " > " + operatorViewLabel(m.journey)
	}
	if m.navigationLevel() > 1 {
		if m.service != "" {
			text += " > " + m.service
		}
		if m.journey != "" {
			label := operatorViewLabel(m.journey)
			if m.journey == "detail" {
				label = "Overview"
				if m.detailTab == 1 {
					label = "Dependencies"
				}
				if m.detailTab == 3 {
					label = "Terminal"
				}
			}
			text += " > " + label
		}
	}
	if m.navigationLevel() == 3 {
		text += " > " + m.navigationTaskLabel()
	}
	return operatorText(text)
}

// Config task labels follow the current draft, including local field/collection switches.
func (m operatorModel) navigationTaskLabel() string {
	if m.reloadShortcutOrigin != nil {
		return "Reload service"
	}
	if m.draft.Action == "config_patch" && !m.draft.Sent && !m.draft.Retired {
		if m.draft.Preview != nil {
			return "Review configuration changes"
		}
		if m.draft.Dirty {
			if m.draft.Catalog != nil {
				return "Collection editor: " + m.draft.Selector
			}
			if m.draft.Selector != "" {
				return "Field editor: " + m.draft.Selector
			}
			return "Configuration editor"
		}
	}
	return "Task"
}
func (m *operatorModel) navigationGo(journey string, root bool) tea.Cmd {
	m.rememberJourneyPosition()
	m.stopLogFollow()
	m.invalidate()
	if m.service == "" && m.journey != journey && operatorRoot(m.journey) == operatorRoot(journey) {
		m.navigationItem = ""
		m.navigationItemID = ""
	}
	m.journey = journey
	m.focus = 1
	if root {
		m.service = ""
		m.navigationParent = nil
		m.navigationItem = ""
		m.navigationItemID = ""
	}
	m.restoreJourneyPosition()
	return m.load(nil)
}
func (m *operatorModel) navigationEnter() {
	level := m.navigationLevel()
	m.navigationParent = &operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
	if level == 1 {
		m.navigationParent.Service = ""
	}
}
func (m *operatorModel) navigationBack() tea.Cmd {
	parent := m.navigationParent
	if parent == nil {
		parent = &operatorNavigationFrame{Journey: "overview"}
	}
	m.rememberJourneyPosition()
	m.stopLogFollow()
	m.invalidate()
	m.journey, m.service, m.focus = parent.Journey, parent.Service, 1
	m.row, m.scroll, m.detailTab, m.configTab = parent.Row, parent.Scroll, parent.DetailTab, parent.ConfigTab
	m.navigationParent = nil
	m.navigationItem = ""
	m.navigationItemID = ""
	return m.load(nil)
}
func (m *operatorModel) navigationKey(key tea.KeyMsg) (tea.Cmd, bool) {
	m.navigationResumeLocalKeys()
	k := key.String()
	level := m.navigationLevel()
	if level == 3 {
		if m.reloadShortcutPending {
			if k == "esc" {
				return m.restoreReloadShortcut(), true
			}
			return nil, true
		}
		if m.navigationInspection != "" {
			if k == "enter" && m.navigationInspectionAction == "instance" {
				m.navigationInspection = ""
				m.navigationInspectionAction = ""
				m.navigationTaskOpen = false
				return m.selectInstance(), true
			}
			if k == "esc" {
				m.navigationInspection = ""
				m.navigationInspectionAction = ""
				m.navigationTaskOpen = false
			}
			return nil, true
		}
		if m.navigationTaskOpen && !m.navigationTask() {
			if k == "esc" {
				if m.reloadShortcutOrigin != nil {
					return m.restoreReloadShortcut(), true
				}
				m.navigationTaskOpen = false
				if origin := m.navigationTaskOrigin; origin != nil && origin.Journey == m.journey && origin.Service == m.service {
					m.row, m.scroll, m.detailTab, m.configTab = origin.Row, origin.Scroll, origin.DetailTab, origin.ConfigTab
				}
				m.navigationTaskOrigin = nil
				if !m.loading && m.pageSelectionCurrent() {
					m.clampJourneyPosition()
				}
				return nil, true
			}
			switch k {
			case "C", "x", "r":
				return nil, false
			}
			return nil, true
		}
		return nil, false
	}
	if k == "L" && level == 2 && m.service != "" {
		if m.loading || !m.pageSelectionCurrent() || m.formReadFailed() || m.mutationBlocked() {
			return nil, true
		}
		origin := operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
		cmd := m.openServiceAction("lifecycle")
		m.reloadShortcutOrigin = &origin
		m.reloadShortcutPending = true
		m.pendingLifecycleAction = "service_reload"
		return cmd, true
	}
	if (k == "A" || k == "Z") && level == 1 && m.journey == "fleet" {
		if m.loading || !m.pageSelectionCurrent() || m.formReadFailed() || m.mutationBlocked() {
			return nil, true
		}
		action := api.OperatorStartAll
		if k == "Z" {
			action = api.OperatorStopAll
		}
		for index, binding := range m.fleetBindings() {
			if binding.ActionID == action {
				m.navigationEnter()
				m.row, m.scroll = index, index
				m.navigationItemID = m.navigationSelectedIdentity()
				m.navigationItem = fleetActionLabel(action, false)
				m.fleetShortcutAction = action
				return nil, true
			}
		}
		m.warning = "Runtime action unavailable in current Core response."
		return nil, true
	}
	if k == "alt+c" && level == 1 && m.journey == "instances" {
		return m.cycleConfiguredProfile(), true
	}
	if level == 1 && (k == "e" || k == "C" || k == "c") {
		return nil, true
	}
	if k == "tab" || k == "shift+tab" {
		return nil, true
	} // Row selection is always focused.
	if k == "esc" {
		if m.reloadShortcutOrigin != nil {
			return m.restoreReloadShortcut(), true
		}
		if level == 2 {
			return m.navigationBack(), true
		}
		return nil, true
	}
	if len(k) == 1 && k[0] >= '1' && k[0] <= '6' {
		if level == 1 {
			return m.navigationGo(operatorRoots[int(k[0]-'1')], true), true
		}
		return nil, true
	}
	if level == 1 && (k == "[" || k == "]") {
		sections := m.navigationPeers()
		if len(sections) > 1 {
			direction, index := 1, 0
			if k == "[" {
				direction = -1
			}
			for i, section := range sections {
				if m.navigationSectionCurrent(section) {
					index = i
				}
			}
			next := sections[(index+len(sections)+direction)%len(sections)]
			return m.navigationGo(next.Journey, true), true
		}
		return nil, true
	}
	if k == "left" || k == "right" {
		direction := 1
		if k == "left" {
			direction = -1
		}
		if level == 1 {
			index := (operatorRoot(m.journey) + len(operatorRoots) + direction) % len(operatorRoots)
			return m.navigationGo(operatorRoots[index], true), true
		}
		sections := m.navigationSections()
		index := 0
		for i, s := range sections {
			if m.navigationSectionCurrent(s) {
				index = i
			}
		}
		next := sections[(index+len(sections)+direction)%len(sections)]
		m.navigationSectionMode(next)
		return m.navigationGo(next.Journey, false), true
	}
	if level == 2 && !(m.journey == "config" && k == "h") {
		for _, section := range m.navigationSections() {
			if k == section.Key {
				m.navigationSectionMode(section)
				return m.navigationGo(section.Journey, false), true
			}
		}
	}
	// These former shortcuts crossed item/view boundaries. Their destinations
	// remain available in the palette; L2 service letters are handled above.
	if k == "g" || k == "alt+c" || k == "R" || k == "a" || k == "d" || k == "l" {
		return nil, true
	}
	if level == 2 && m.navigationItem != "" && (k == "up" || k == "down" || k == "j" || k == "k" || k == "home" || k == "end" || k == "pgup" || k == "pgdown") {
		return nil, true
	}
	if k == "enter" && level == 2 {
		if m.navigationTasksRetired && !m.navigationRetainedTaskPending() {
			m.catalogInstall = nil
			m.registerForm = nil
			m.configHistory.Restore = nil
			m.configHistory.Diff = nil
			m.navigationTasksRetired = false
		}
		if m.navigationItemID != "" && m.navigationItemID != m.navigationSelectedIdentity() {
			m.warning = "Selected item changed. Escape and select it again."
			return nil, true
		}
		if !m.pageSelectionCurrent() || m.formReadFailed() || m.loading {
			return nil, true
		}
		if m.journey == "fleet" && m.fleetShortcutAction != "" {
			bindings := m.fleetBindings()
			if m.row < 0 || m.row >= len(bindings) || bindings[m.row].ActionID != m.fleetShortcutAction {
				m.warning = "Selected runtime action changed. Escape and select it again."
				return nil, true
			}
			m.beginEdit()
			if m.draft.Dirty && m.draft.Action == m.fleetShortcutAction {
				return m.previewDraft(), true
			}
			return nil, true
		}
		if m.journey == "detail" && m.detailTab == 3 {
			return m.beginTerminalView(), true
		}
		switch m.journey {
		case "catalog", "register", "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
			return nil, false
		}
		rows := m.rowLines()
		if m.journey == "instances" && m.row >= 0 && m.row < len(m.instances.Rows) {
			rows = make([]string, len(m.instances.Rows))
			for i, item := range m.instances.Rows {
				rows[i] = strings.Join(operatorInstancesRows([]api.OperatorInstanceRow{item}, m.connections), "\n")
			}
		}
		if m.row < 0 || m.row >= len(rows) {
			return nil, true
		}
		m.navigationInspection = rows[m.row]
		if m.navigationInspection == "" {
			m.navigationInspection = operatorViewLabel(m.journey) + " observation"
		}
		if m.journey == "instances" {
			m.navigationInspectionAction = "instance"
		}
		return nil, true
	}
	if k == "enter" && level == 1 {
		if m.journey == "overview" {
			return nil, false
		}
		if !m.pageSelectionCurrent() || m.loading || m.row < 0 || m.row >= m.rowCount() {
			return nil, true
		}
		rows := m.rowLines()
		if m.row >= len(rows) {
			return nil, true
		}
		identity := m.navigationSelectedIdentity()
		m.navigationEnter()
		m.navigationItemID = identity
		m.navigationItem = rows[m.row]
		return nil, true
	}
	return nil, false
}
func (m operatorModel) navigationFooter() string {
	local := "←/→ / 1–6 views · ↑/↓ rows · Enter open · r refresh"
	if m.navigationLevel() == 1 && len(m.navigationPeers()) > 1 {
		local += " · [/] subviews"
	}
	if m.navigationLevel() == 1 && m.journey == "instances" {
		local += " · Alt+C profile"
	}
	if m.navigationLevel() == 1 && m.journey == "fleet" {
		local = "←/→ views · ↑/↓ rows · Enter open · A Start all · Z Stop all"
	}
	if m.navigationLevel() == 2 {
		local = "←/→/letters sections · Enter task · Esc back · r refresh"
		if m.navigationItem == "" {
			local = "←/→/letters sections · ↑/↓ rows · Enter task · Esc back · r refresh"
		}
	}
	if m.navigationLevel() == 3 {
		local = "Enter continue · Esc back · Ctrl+V quote"
		if m.draft.Action == "config_patch" && m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired {
			local = "Enter review all changes · Esc back · ←/→ cursor · Backspace"
		}
		if m.navigationRetainedStatus() {
			local = "Esc back · r status"
		}
		if m.navigationInspection != "" && m.navigationInspectionAction == "" {
			local = "Esc back"
		}
	}
	if m.navigationLevel() == 2 {
		if m.service != "" {
			local = "←/→ sections · ↑/↓ rows · Enter task · Esc back · L Reload"
		}
		if m.journey == "detail" {
			local += " · t Terminal"
		}
		if m.journey == "config" {
			local += " · h Backups"
		}
		if m.journey == "logs" {
			local += " · / Search · w Follow · f Stream"
		}
	}
	if m.reloadShortcutPending {
		local = "Esc back"
	}
	if (m.navigationLevel() == 2 || m.navigationRetainedStatus()) && m.canReviewCancellation() {
		local += " · C cancel"
	}
	if (m.navigationLevel() != 3 || m.navigationRetainedStatus()) && !m.mutationBlocked() && m.operation != nil && m.operation.Operation.CanClear() && !m.legacyRecord {
		local += " · x clear settled"
	}
	return local
}
func (m operatorModel) navigationTabs() string {
	if m.navigationLevel() == 3 {
		return ""
	}
	parts := []string{}
	if m.navigationLevel() == 1 {
		for i, label := range operatorRootLabels {
			text := fmt.Sprintf("%d %s", i+1, label)
			if i == operatorRoot(m.journey) {
				text = "[" + text + "]"
			}
			parts = append(parts, text)
		}

	} else {
		for _, s := range m.navigationSections() {
			text := s.Key + " " + s.Label
			if m.navigationSectionCurrent(s) {
				text = "[" + text + "]"
			}
			parts = append(parts, text)
		}
	}
	return strings.Join(parts, "  ")
}

const operatorGlobalFooter = "? Help · :/Ctrl+K Palette · q Quit · Ctrl+C"

func (m operatorModel) navigationSectionCurrent(s operatorSection) bool {
	if s.Journey != m.journey {
		return false
	}
	if s.Journey != "detail" {
		return true
	}
	switch s.Key {
	case "B":
		return m.detailTab == 1
	case "t":
		return m.detailTab == 3
	default:
		return m.detailTab == 0
	}
}
func (m *operatorModel) navigationSectionMode(s operatorSection) {
	if s.Journey != "detail" {
		return
	}
	switch s.Key {
	case "B":
		m.detailTab = 1
	case "t":
		m.detailTab = 3
	default:
		m.detailTab = 0
	}
}

func (m operatorModel) navigationSelectedIdentity() string {
	if m.row < 0 {
		return ""
	}
	if m.journey == "instances" {
		if m.row < len(m.instances.Rows) {
			return m.instances.Rows[m.row].ID
		}
		return ""
	}
	rows := m.rowLines()
	if m.row < len(rows) {
		return rows[m.row]
	}
	return ""
}

func (m operatorModel) navigationRetainedTaskPending() bool {
	return m.catalogInstall != nil && m.catalogInstall.Sent || m.registerForm != nil && m.registerForm.Sent || m.configHistory.Restore != nil && m.configHistory.Restore.Sent
}

func (m *operatorModel) configHistoryKeyScoped(key tea.KeyMsg) (tea.Cmd, bool) {
	m.navigationResumeLocalKeys()
	if m.navigationTasksRetired {
		return nil, false
	}
	return m.configHistoryKey(key)
}

func (m *operatorModel) navigationResumeLocalKeys() {
	if m.navigationTasksRetired && !m.navigationRetainedTaskPending() {
		m.catalogInstall = nil
		m.registerForm = nil
		m.configHistory.Restore = nil
		m.navigationTasksRetired = false
	}
}

// Escape retires the visible task, while a dispatched owner remains available
// to admit its exact original response. Nested previews are one L3 task.
func (m *operatorModel) navigationEscapeOwnedTask() bool {
	if m.navigationTasksRetired {
		return false
	}
	owned := m.catalogInstall != nil || m.registerForm != nil || m.configHistory.Restore != nil || m.configHistory.Diff != nil
	if !owned {
		return false
	}
	if m.catalogInstall != nil && !m.catalogInstall.Sent {
		m.catalogInstall = nil
	}
	if m.registerForm != nil && !m.registerForm.Sent {
		m.registerForm = nil
	}
	if m.configHistory.Restore != nil && !m.configHistory.Restore.Sent {
		m.configHistory.Restore = nil
	}
	m.configHistory.Diff = nil
	m.navigationTasksRetired = m.navigationRetainedTaskPending()
	if !m.navigationTasksRetired {
		if m.cancel != nil {
			m.cancel()
			m.cancel = nil
		}
		m.request++
		m.loading = false
	}
	m.navigationTaskOpen = false
	return true
}

func (m operatorModel) navigationRetainedStatus() bool {
	return m.navigationTaskOpen && !m.navigationTask()
}

// Keep the selected root and peer visible together even when the full strip
// cannot fit. Peer windows contain labels only; bracket keys cycle the siblings.
func (m operatorModel) navigationRootTabs(width int) string {
	sections := m.navigationPeers()
	if len(sections) < 2 {
		return ""
	}
	rootText := m.navigationTabs()
	peers := make([]string, len(sections))
	active := 0
	for i, section := range sections {
		peers[i] = section.Label
		if m.navigationSectionCurrent(section) {
			peers[i] = "[" + section.Label + "]"
			active = i
		}
	}
	prefix := rootText + " │ [/] "
	if ansi.StringWidth(prefix)+ansi.StringWidth(peers[active]) > width {
		roots := make([]string, len(operatorRootLabels))
		for i, label := range operatorRootLabels {
			roots[i] = label
			if i == operatorRoot(m.journey) {
				roots[i] = fmt.Sprintf("[%d %s]", i+1, label)
			}
		}
		prefix = strings.Join(roots, " ") + " │ [/] "
	}
	budget := width - ansi.StringWidth(prefix)
	start, end := active, active+1
	used := ansi.StringWidth(peers[active])
	for start > 0 || end < len(peers) {
		advanced := false
		if start > 0 && used+3+ansi.StringWidth(peers[start-1]) <= budget {
			start--
			used += 3 + ansi.StringWidth(peers[start])
			advanced = true
		}
		if end < len(peers) && used+3+ansi.StringWidth(peers[end]) <= budget {
			used += 3 + ansi.StringWidth(peers[end])
			end++
			advanced = true
		}
		if !advanced {
			break
		}
	}
	return padLine(prefix+strings.Join(peers[start:end], " · "), width)
}

func (m operatorModel) navigationPeers() []operatorSection {
	if m.service != "" {
		return nil
	}
	switch operatorRoot(m.journey) {
	case 2, 4:
		return m.navigationSections()
	}
	return nil
}

// Restore presentation from the shortcut origin through a fresh admitted read.
func (m *operatorModel) restoreReloadShortcut() tea.Cmd {
	origin := m.reloadShortcutOrigin
	if origin == nil {
		return nil
	}
	m.navigationTaskOpen = false
	m.navigationTaskOrigin = nil
	m.invalidate()
	m.journey, m.service = origin.Journey, origin.Service
	m.row, m.scroll, m.detailTab, m.configTab = origin.Row, origin.Scroll, origin.DetailTab, origin.ConfigTab
	if m.journey == "config" && m.configTab == 1 {
		return m.reloadConfigHistory()
	}
	return m.load(nil)
}
