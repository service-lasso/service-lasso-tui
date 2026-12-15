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
	{"o", "Overview", "detail"}, {"a", "Actions", "lifecycle"}, {"l", "Logs", "logs"}, {"c", "Config", "config"}, {"b", "Backups", "config"}, {"s", "Setup", "setup"}, {"u", "Updates", "updates"}, {"t", "Terminal", "detail"}, {"r", "Recovery", "recovery"},
	{"d", "Dependencies", "detail"}, {"e", "Endpoints", "endpoints"}, {"v", "Variables", "variables"}, {"h", "Health", "health_history"}, {"i", "History", "history"}, {"m", "Metadata", "metadata"}, {"p", "Access", "service_access"}, {"k", "Secrets", "service_secrets"},
}

func operatorRoot(journey string) int {
	switch journey {
	case "service_access", "service_secrets":
		return 0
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
	return m.listFilterCurrent() && m.listFilter.Focused || m.configExternal != nil || m.logViewer.Active || m.reloadShortcutPending || m.navigationInspection != "" || m.terminal != nil || m.pinnedRelease != nil || m.catalogInstall != nil && !m.navigationTasksRetired || m.registerForm != nil && !m.navigationTasksRetired || m.logSearchDraft != nil || m.cancelReviewID != "" || m.declaredReadReview || m.configHistory.Restore != nil && !m.navigationTasksRetired || m.configHistory.Diff != nil && !m.navigationTasksRetired || !m.draft.Sent && !m.draft.Retired && (m.draft.Dirty || m.draft.Preview != nil)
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
		return []operatorSection{{"s", "Security", "security"}, {"m", "MCP", "mcp"}, {"N", "Network", "network"}, {"i", "Installed", "installed"}, {"R", "Routes", "routes"}, {"t", "Telemetry", "telemetry"}, {"b", "Secrets broker", "secrets_broker"}, {"g", "Register", "register"}, {"x", "Runtime", "runtime"}, {"v", "Variables", "admin_variables"}}
	}
	if m.journey == "" {
		return []operatorSection{{"o", "Stack", "overview"}}
	}
	return []operatorSection{{"o", operatorViewLabel(m.journey), m.journey}}
}
func (m operatorModel) navigationBreadcrumb() string {
	root := operatorRoot(m.journey)
	if m.journey == "fleet" && m.service == "" && m.navigationLevel() == 3 {
		action := ""
		if m.draft.Scope == api.OperatorRuntimeScope && api.OperatorFleetAction(m.draft.Action) {
			action = m.draft.Action
		} else if !m.draft.Dirty && m.operation != nil && m.operation.Operation.Scope == api.OperatorRuntimeScope && api.OperatorFleetAction(m.operation.Operation.ActionID) {
			action = m.operation.Operation.ActionID
		}
		if action != "" {
			label := fleetActionLabel(action, false)
			if action == api.OperatorSetAutostart {
				label = "Automatic startup"
			}
			return "L3 · Fleet > " + label
		}
	}

	text := fmt.Sprintf("L%d · %s", m.navigationLevel(), operatorRootLabels[root])
	if m.navigationLevel() == 1 && len(m.navigationPeers()) > 1 {
		if label := operatorViewLabel(m.journey); label != operatorRootLabels[root] {
			text += " > " + label
		}
	}
	if m.navigationLevel() > 1 {
		if m.service != "" {
			text += " > " + m.service
		}
		if m.journey != "" {
			label := operatorViewLabel(m.journey)
			if m.journey == "config" && m.configTab == 1 {
				label = "Backups"
			}
			if m.serviceShortcutAction != "" && m.navigationLevel() == 2 {
				label = serviceShortcutLabel(m.serviceShortcutAction)
			}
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
	if m.listFilterCurrent() && m.listFilter.Focused {
		return "Filter list"
	}
	if m.configExternal != nil {
		return "External YAML editor"
	}
	if m.logViewer.Active {
		return "Logs viewer"
	}
	if m.serviceShortcutAction != "" {
		return serviceShortcutLabel(m.serviceShortcutAction)
	}
	if m.reloadShortcutOrigin != nil {
		if m.serviceShortcutAction != "" {
			return serviceShortcutLabel(m.serviceShortcutAction)
		}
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
	m.navigationResumeLocalKeys()
	m.variableCopyNotice = ""
	if journey != "fleet" {
		m.declineFleetRestart()
	}
	sectionTab := m.configTab
	m.rememberJourneyPosition()
	m.stopLogFollow()
	if m.service != "" {
		m.navigationItem = ""
		m.navigationItemID = ""
	}
	m.invalidate()
	if journey == "config" {
		m.configTab = sectionTab
	}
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
	if journey == "config" && m.configTab == 1 {
		return m.loadConfigHistory(nil)
	}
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
	if records, ok := m.adminRecords(); ok && parent != nil && m.navigationItemID != "" {
		copy := *parent
		parent = &copy
		for i, r := range records {
			if r.ID == m.navigationItemID {
				parent.Row = i
				break
			}
		}
	}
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

func (m operatorModel) navigationTabs() string {
	if m.navigationLevel() == 3 {
		return ""
	}
	if m.navigationLevel() == 2 && len(m.navigationSections()) < 2 {
		return operatorViewLabel(m.journey) + " item"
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
	if s.Journey == "config" {
		return (s.Key == "b") == (m.configTab == 1)
	}
	if s.Journey != "detail" {
		return true
	}
	switch s.Key {
	case "d":
		return m.detailTab == 1
	case "t":
		return m.detailTab == 3
	default:
		return m.detailTab == 0
	}
}
func (m *operatorModel) navigationSectionMode(s operatorSection) {
	if s.Journey == "config" {
		m.configTab = 0
		if s.Key == "b" {
			m.configTab = 1
		}
		return
	}
	if s.Journey != "detail" {
		return
	}
	switch s.Key {
	case "d":
		m.detailTab = 1
	case "t":
		m.detailTab = 3
	default:
		m.detailTab = 0
	}
}

func (m operatorModel) navigationSelectedIdentity() string {
	if records, ok := m.adminRecords(); ok {
		if m.row >= 0 && m.row < len(records) {
			return records[m.row].ID
		}
		return ""
	}
	if m.journey == "queue" && m.row >= 0 && m.row < len(m.queue.Rows) {
		return m.queue.Rows[m.row].RowID
	}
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
	case 0:
		if m.journey == "overview" || m.journey == "graph" {
			return []operatorSection{{"", "Services", "overview"}, {"", "Graph", "graph"}}
		}
	case 2, 4:
		return m.navigationSections()
	}
	return nil
}

// Restore presentation from the shortcut origin through a fresh admitted read.
func (m *operatorModel) restoreReloadShortcut() tea.Cmd {
	origin := m.reloadShortcutOrigin
	if origin == nil {
		if m.cancel != nil {
			m.cancel()
			m.cancel = nil
		}
		m.request++
		m.loading = false
		m.reloadShortcutPending = false
		m.navigationTaskOpen = false
		m.draft = operatorDraft{}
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
