package app

import (
	"strconv"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func serviceActionForKey(key string) string {
	return map[string]string{"S": "service_start", "X": "service_stop", "R": "service_restart", "L": "service_reload", "D": "service_remove_retain_data"}[key]
}
func serviceShortcutLabel(action string) string {
	if action == "service_remove_retain_data" {
		return "Remove service"
	}
	return operatorLifecycleLabel(action) + " service"
}

func fleetShortcutForKey(key string) string {
	return map[string]string{"A": api.OperatorStartAll, "Z": api.OperatorStopAll, "O": api.OperatorReload, "U": api.OperatorSetAutostart, "W": "restart_all"}[key]
}
func activityActionForKey(journey, key string) string {
	if journey == "inbox" {
		return map[string]string{"m": "inbox_mark_read", "H": "inbox_set_visibility"}[key]
	}
	if journey == "queue" {
		return map[string]string{"P": "queue_plan_execute", "K": "queue_acknowledge", "Y": "queue_defer"}[key]
	}
	return ""
}

func (m *operatorModel) openServiceShortcut(action string) tea.Cmd {
	if m.fleetRestartStartDispatched() {
		return nil
	}
	m.declineFleetRestart()
	journey := "lifecycle"
	if action == "service_remove_retain_data" {
		journey = "removal"
	}
	service, generation := m.focusedActionService()
	cached := m.cachedServiceActions(service, generation)
	origin := operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
	root := m.navigationLevel() == 1
	command := m.openServiceAction(journey)
	if m.service == "" {
		return nil
	}
	m.serviceShortcutAction = action
	m.pendingLifecycleAction = action
	if root {
		m.navigationItem = serviceShortcutLabel(action)
	}
	if !root {
		m.reloadShortcutOrigin = &origin
		m.reloadShortcutPending = true
	}
	if cached != nil && (action != "service_remove_retain_data" || cached.Removal != nil) {
		if m.cancel != nil {
			m.cancel()
			m.cancel = nil
		}
		m.loading = false
		m.lifecycle = &cached.Lifecycle
		m.removal = cached.Removal
		m.acceptPageSelection(m.ticket())
		m.selectServiceShortcut()
		if !root {
			return m.beginServiceShortcut()
		}
		return nil
	}
	return command
}

// Only a still-owned shortcut may acquire its queued foreground read while
// its L3 loading view suppresses ordinary background publication.
func (m operatorModel) ownsServiceShortcutRead(pending *observationPending) bool {
	if pending == nil || pending.Cursor != nil || !m.current(pending.Ticket) || !m.reloadShortcutPending || m.reloadShortcutOrigin == nil || m.reloadShortcutOrigin.Service != m.service || m.serviceShortcutAction == "" || m.pendingLifecycleAction != m.serviceShortcutAction || m.draft.Dirty || m.draft.Sent || m.draft.Preview != nil {
		return false
	}
	switch m.serviceShortcutAction {
	case "service_start", "service_stop", "service_restart", "service_reload":
		return m.journey == "lifecycle"
	case "service_remove_retain_data":
		return m.journey == "removal"
	}
	return false
}
func (m operatorModel) queuedServiceShortcutRead() bool {
	return m.ownsServiceShortcutRead(m.observations[m.observationScope()].Pending)
}

func (m *operatorModel) selectServiceShortcut() {
	if m.serviceShortcutAction == "service_remove_retain_data" {
		m.row, m.scroll = 0, 0
		return
	}
	if m.lifecycle != nil {
		for index, capability := range m.lifecycle.Capabilities {
			if capability.ID == m.serviceShortcutAction {
				m.row, m.scroll = index, index
				return
			}
		}
	}
	m.row, m.scroll = -1, 0
}

func (m *operatorModel) beginServiceShortcut() tea.Cmd {
	m.reloadShortcutPending = true
	m.navigationTaskOpen = true
	m.selectServiceShortcut()
	m.reloadShortcutPending = false
	if m.canStartLocalEdit() {
		m.beginEdit()
		if m.draft.Dirty && m.draft.Action == m.serviceShortcutAction {
			m.reloadShortcutPending = false
			return m.previewDraft()
		}
	}
	m.reloadShortcutPending = true
	reason := "Action not reported by Core."
	if m.lifecycle != nil {
		reason = operatorReason(m.lifecycle.Availability)
		for _, capability := range m.lifecycle.Capabilities {
			if capability.ID == m.serviceShortcutAction {
				reason = operatorReason(capability.Availability)
			}
		}
	}
	if m.removal != nil && m.serviceShortcutAction == "service_remove_retain_data" {
		reason = operatorReason(m.removal.Availability)
	}
	m.warning = serviceShortcutLabel(m.serviceShortcutAction) + " unavailable · " + reason
	return nil
}

func (m *operatorModel) openActivityShortcut(action string) tea.Cmd {
	if m.navigationLevel() == 1 {
		if !m.localEnterAvailable() {
			return nil
		}
		m.navigationEnter()
		m.navigationItemID = m.navigationSelectedIdentity()
		m.navigationItem = "Selected activity item"
		m.activityShortcutAction = action
		return nil
	}
	m.activityShortcutAction = action
	return m.beginActivityShortcut()
}
func (m *operatorModel) beginActivityShortcut() tea.Cmd {
	action := m.activityShortcutAction
	m.beginEdit()
	if !m.draft.Dirty {
		return nil
	}
	if action == "queue_plan_execute" && (m.draft.QueueRow == nil || m.draft.QueueRow.PlanID == nil) {
		m.draft = operatorDraft{}
		m.warning = "Selected queue item has no executable plan."
		return nil
	}
	m.draft.Action = action
	switch action {
	case "inbox_set_visibility":
		m.setEditorText("hidden")
		if m.draft.InboxRow.Visibility == "hidden" {
			m.setEditorText("visible")
		}
	case "queue_acknowledge":
		m.setEditorText("acknowledge")
	case "queue_defer":
		m.setEditorText("")
	}
	if action == "queue_plan_execute" {
		return m.previewDraft()
	}
	return nil
}

// A favorite uses the same context, generation and revision checks as the
// metadata editor. The direct result owner records dispatch and rejects replay.
func (m *operatorModel) toggleFavorite() tea.Cmd {
	rows := m.overviewServices()
	if !m.stackServiceOpenAvailable() || m.mutationBlocked() {
		return nil
	}
	service := rows[m.row]
	meta, ok := m.observedMetadata(service.ServiceID, service.Generation)
	if !ok || meta.Favorite == nil || meta.SourceRevision == nil {
		m.warning = "Favorite metadata unavailable for this service."
		return nil
	}
	m.draft = operatorDraft{ReadConnection: m.epoch, ReadSelection: m.selection, ReadJourney: m.journey, ReadService: m.service, ReadFilter: m.filter(), Service: service.ServiceID, Context: m.binding, MetadataGeneration: service.Generation, Action: "service_meta_patch", Expected: *meta.SourceRevision, Selector: "favorite", Text: strconv.FormatBool(!*meta.Favorite), Dirty: true, Review: true}
	return m.submitDirect()
}
