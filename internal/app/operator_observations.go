package app

import (
	"context"
	"errors"
	"fmt"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m operatorModel) observationScope() observationScope {
	section := 0
	if m.journey == "config" {
		section = m.configTab
	}
	return observationScope{Selection: m.pageSelection(), Journey: m.journey, Section: section}
}
func (m operatorModel) observationInterval() time.Duration {
	return m.cadenceInterval(observationCadence(m.journey, m.service != "" && operatorJourneyNeedsService(m.journey)))
}
func (m *operatorModel) setObservation(scope observationScope, p observationPoll) {
	next := make(map[observationScope]observationPoll, len(m.observations)+1)
	for k, v := range m.observations {
		if k != scope && k.Selection.Epoch == m.epoch && k.Selection.Binding == m.binding && (v.InFlight || m.keepObservation(k)) {
			next[k] = v
		}
	}
	if p.InFlight || m.keepObservation(scope) {
		next[scope] = p
	}
	m.observations = next
}
func (m *operatorModel) nextObservationTick() tea.Cmd {
	if m.observationScheduled {
		return nil
	}
	m.observationScheduled = true
	m.observationTimer++
	epoch, serial := m.epoch, m.observationTimer
	return tea.Tick(time.Second, func(at time.Time) tea.Msg { return operatorObservationTick{epoch, serial, at} })
}

// A manually accumulated page belongs to its original snapshot. Its live first
// page is kept separately, so no cursor or row crosses snapshot identities.
func (m operatorModel) observationPaged() bool {
	switch m.journey {
	case "config":
		return m.configTab == 1 && m.configHistory.Pages > 1
	case "overview":
		return len(m.services.seenCursors) > 0
	case "graph":
		return len(m.graph.seenCursors) > 0
	case "variables":
		return len(m.variables.seenCursors) > 0
	case "endpoints":
		return len(m.endpoints.seenCursors) > 0
	case "health_history":
		return len(m.health.seenCursors) > 0
	case "history":
		return len(m.history.seenCursors) > 0
	case "inbox":
		return len(m.inbox.seenCursors) > 0
	case "queue":
		return len(m.queue.seenCursors) > 0
	case "audit":
		return len(m.audit.seenCursors) > 0
	case "logs":
		return len(m.logs.seenCursors) > 0
	case "recovery":
		return len(m.recoveryHistory.seenCursors) > 0
	case "service_access":
		return len(m.serviceSecurity.seenCursors) > 0
	case "security":
		return len(m.security.seenCursors) > 0
	case "mcp":
		return len(m.mcp.seenCursors) > 0
	case "network":
		return len(m.network.seenCursors) > 0
	case "installed":
		return len(m.installed.seenCursors) > 0
	case "routes":
		return len(m.routes.seenCursors) > 0
	case "telemetry":
		return len(m.telemetry.seenCursors) > 0
	case "service_secrets":
		return len(m.serviceBroker.seenCursors) > 0
	case "secrets_broker":
		return len(m.secretsBroker.seenCursors) > 0
	case "catalog":
		return len(m.catalog.seenCursors) > 0
	case "instances":
		return len(m.instances.seenCursors) > 0
	}
	return false
}
func (m operatorModel) observationEligible() bool {
	if m.client == nil || m.ctx == nil || m.discovery == nil || m.bootInFlight || m.loading || m.observationOverlay() || m.navigationTask() || m.navigationTaskOpen || m.terminal != nil {
		return false
	}
	if m.terminalRefreshInFlight && m.operation != nil && m.operation.Operation.ServiceID == m.service && m.journey == "detail" {
		return false
	}
	if m.journey == "overview" && (m.overviewPaused || m.focus != 1) {
		return false
	}
	if m.journey == "logs" && m.followLogsCurrent() {
		return false
	}
	if m.journey == "config" && m.configTab == 1 {
		return m.binding.Valid() && api.OperatorServiceID(m.service)
	}
	allowed, _ := operatorReadAdmission(m.discovery, m.journey)
	return allowed
}
func (m *operatorModel) observeVisible(now time.Time) tea.Cmd {
	active := 0
	for _, p := range m.observations {
		if p.InFlight {
			active++
		}
	}
	if active >= 16 || !m.observationEligible() {
		return nil
	}
	scope := m.observationScope()
	p := m.observations[scope]
	_, ok := p.begin(now, m.observationInterval(), true, false)
	if !ok {
		return nil
	}
	m.observationSequence++
	serial := m.observationSequence
	p.Serial = serial
	// load owns a foreground request, so create its command on an isolated value.
	// Do not cancel a foreground owner or expose its loading flag to keyboard code.
	m.observationGate(scope)
	reader := *m
	reader.cancel = nil
	reader.observations = nil
	reader.request--
	command := reader.loadRead(nil, true)
	if command == nil {
		return nil
	}
	ticket := m.ticket()
	m.setObservation(scope, p)
	if m.observationCancels == nil {
		m.observationCancels = map[observationScope]context.CancelFunc{}
	}
	m.observationCancels[scope] = reader.cancel
	return func() tea.Msg {
		return operatorObserved{Scope: scope, Ticket: ticket, Serial: serial, Loaded: command().(operatorLoaded)}
	}
}
func (m *operatorModel) acceptObservationResult(msg operatorObserved, now time.Time) tea.Cmd {
	if msg.Settlement {
		return m.acceptSettlementStack(msg, now)
	}
	p, ok := m.observations[msg.Scope]
	if !ok || !p.InFlight || p.Serial != msg.Serial {
		return nil
	}
	// A read may finish after navigation or a foreground refresh. Release its slot
	// but never publish bytes into a different selection or active editor.
	if !m.current(msg.Ticket) || msg.Scope != m.observationScope() || m.loading || m.observationOverlay() || m.navigationTask() || m.navigationTaskOpen || m.terminal != nil {
		p.InFlight = false
		p.Due = now
		m.setObservation(msg.Scope, p)
		return nil
	}
	if m.observationPaged() || p.Pending != nil && p.Pending.Cursor != nil {
		err := msg.Loaded.Err
		if err == nil {
			validator := *m
			validator.metadata = nil
			validator.metadataCurrent = nil
			err = validator.applyObservationLoaded(msg.Loaded)
		}
		p.finish(msg.Serial, now, m.observationInterval(), err == nil)
		if err != nil {
			p.RetentionAllowed = observationRetentionAllowed(err)
			if !p.RetentionAllowed {
				m.observationForegroundSelection = observationSelection{}
			}
		}
		m.setObservation(msg.Scope, p)
		if err == nil {
			m.setObservationPreview(msg.Scope, msg.Loaded)
		} else {
			if msg.Loaded.Err == nil {
				m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
			}
			m.adminReadFailed(err)
			if !p.RetentionAllowed && !operatorAdminJourney(m.journey) {
				m.errorText = api.SafeError(err)
			}
			if !p.RetentionAllowed {
				m.markPageStale()
				m.markFormReadFailed()
				if m.journey == "config" && m.configTab == 1 {
					m.configHistory.Stale = true
				}
			}
		}
		return nil
	}
	err := msg.Loaded.Err
	selected, offset := m.foregroundObservationSelection(msg.Ticket)
	if err == nil {
		err = m.applyObservationLoaded(msg.Loaded)
	}
	p.finish(msg.Serial, now, m.observationInterval(), err == nil)
	if err != nil {
		p.RetentionAllowed = observationRetentionAllowed(err)
		if !p.RetentionAllowed {
			m.observationForegroundSelection = observationSelection{}
		}
	}
	m.setObservation(msg.Scope, p)
	if err != nil {
		if msg.Loaded.Err == nil {
			m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
		}
		m.adminReadFailed(err)
		if !p.RetentionAllowed && !operatorAdminJourney(m.journey) {
			m.errorText = api.SafeError(err)
		}
		m.markPageStale()
		m.markFormReadFailed()
		if m.journey == "config" && m.configTab == 1 {
			m.configHistory.Stale = true
		}
		return nil
	}
	p.Displayed = now
	m.setObservation(msg.Scope, p)
	m.acceptPageSelection(msg.Ticket)
	m.errorText = ""
	if m.journey == "overview" {
		m.overviewObservedAt = now
	}
	m.restoreObservationSelection(selected, offset)
	m.observationForegroundSelection = observationSelection{}
	if read, ok := msg.Loaded.Data.(operatorOverviewRead); ok {
		return tea.Batch(m.refreshStackChecks(read, msg.Ticket, true), m.refreshStackRuntime(read, msg.Ticket, true))
	}
	return nil
}
func (m operatorModel) observationStatus(now time.Time) string {
	if m.discovery == nil {
		return m.observationBootstrap.status(now, time.Second)
	}
	p := m.observations[m.observationScope()]
	if m.journey == "logs" && m.logViewer.Active && !m.followLogs && !m.observationDisplayBlocked() {
		if p.Observed.IsZero() {
			return "paused"
		}
		label := "read"
		if p.Failures > 0 {
			label = "stale"
		}
		return fmt.Sprintf("paused · %s %ds", label, observationAge(now, p.Observed))
	}
	retained := func(status string) string {
		if !m.observationPaged() && !m.observationHasUnpublishedPreview() {
			return status
		}
		age := p.Displayed
		if age.IsZero() {
			age = p.Observed
		}
		label := "retained read"
		if m.observationPaged() {
			label = "retained pages"
		}
		return fmt.Sprintf("%s · %s %ds", status, label, observationAge(now, age))
	}
	if p.Failures > 0 {
		return retained(p.status(now, m.observationInterval()))
	}
	if m.errorText != "" {
		return "✕ offline"
	}
	if m.observationPageStale() || m.pageSelectionExpired(now) {
		if !p.Observed.IsZero() {
			return fmt.Sprintf("◌ stale %ds", observationAge(now, p.Observed))
		}
		return "◌ stale · age unavailable"
	}
	if m.journey == "overview" && m.overviewPaused {
		return "paused"
	}
	if m.observationPaged() || m.observationHasUnpublishedPreview() {
		return retained(p.status(now, m.observationInterval()))
	}
	if m.journey == "logs" && m.followLogsCurrent() {
		return "● live 1s"
	}
	if !p.Observed.IsZero() {
		return p.status(now, m.observationInterval())
	}
	if m.loading {
		return "connecting"
	}
	if m.pageSelectionCurrent() && !(m.journey == "config" && m.configTab == 1) {
		return fmt.Sprintf("● live %ds", int(m.observationInterval()/time.Second))
	}
	return "connecting"
}

// Foreground successful/failed reads seed the same scope receipt without owning
// a second request. A manual refresh therefore resets failed-read backoff too.
func (m *operatorModel) observedForeground(msg operatorLoaded, now time.Time) {
	if !m.current(msg.Ticket) {
		return
	}
	scope := m.observationScope()
	p := m.observations[scope]
	if msg.Err == nil && m.errorText == "" && m.pageSelectionCurrent() {
		p.Observed = now
		p.Displayed = now
		p.Failures = 0
		p.RetentionAllowed = true
		p.Due = now.Add(m.observationInterval())
	} else {
		p.Serial++
		p.InFlight = true
		p.finish(p.Serial, now, m.observationInterval(), false)
		p.RetentionAllowed = observationRetentionAllowed(msg.Err)
		if !p.RetentionAllowed {
			m.observationForegroundSelection = observationSelection{}
		}
	}
	m.setObservation(scope, p)
}

func (m *operatorModel) setObservationPreview(scope observationScope, loaded operatorLoaded) {
	previews := make(map[observationScope]operatorLoaded, len(m.observationPreviews)+1)
	for k, v := range m.observationPreviews {
		if k.Selection.Epoch == m.epoch && k.Selection.Binding == m.binding && m.keepObservation(k) {
			previews[k] = v
		}
	}
	if m.keepObservation(scope) {
		previews[scope] = loaded
	}
	m.observationPreviews = previews
}

// A settled operation invalidates Stack observations exactly once. Core's
// existing terminal refresh still reads the original affected service. Neither
// reader selects an operation ID, replays an action or clears custody.
func (m *operatorModel) observeSettlementStack(now time.Time) tea.Cmd {
	if m.operation == nil || !m.operation.Operation.CanClear() || m.observationSettledID == m.operation.Operation.OperationID || m.discovery == nil || m.client == nil || m.ctx == nil {
		return nil
	}
	if m.journey == "overview" && m.loading {
		return nil
	}
	reader := *m
	reader.journey = "overview"
	reader.service = ""
	if saved, ok := m.pageSelections["overview"]; ok && saved.Epoch == m.epoch && saved.Binding == m.binding {
		reader.service = saved.Service
		reader.filters = map[string]string{}
		for k, v := range m.filters {
			reader.filters[k] = v
		}
		reader.filters["overview"] = saved.Filter
	}
	reader.cancel = nil
	reader.observations = nil
	reader.request--
	allowed, _ := operatorReadAdmission(reader.discovery, "overview")
	if !allowed {
		return nil
	}
	scope := reader.observationScope()
	m.observationGate(scope)
	reader.observationGates = m.observationGates
	p := m.observations[scope]
	if p.Observed.IsZero() {
		p.Observed = m.overviewObservedAt
	}
	if p.Displayed.IsZero() {
		p.Displayed = m.overviewObservedAt
	}
	if p.InFlight {
		return nil
	}
	p.begin(now, 5*time.Second, true, true)
	m.observationSequence++
	serial := m.observationSequence
	p.Serial = serial
	command := reader.loadRead(nil, true)
	if command == nil {
		return nil
	}
	m.observationSettledID = m.operation.Operation.OperationID
	m.setObservation(scope, p)
	ticket := reader.ticket()
	ticket.Request = m.request
	return func() tea.Msg {
		return operatorObserved{Scope: scope, Ticket: ticket, Serial: serial, Settlement: true, Loaded: command().(operatorLoaded)}
	}
}
func (m *operatorModel) acceptSettlementStack(msg operatorObserved, now time.Time) tea.Cmd {
	p, ok := m.observations[msg.Scope]
	if !ok || !p.InFlight || p.Serial != msg.Serial || msg.Ticket.Connection != m.epoch || msg.Ticket.Binding != m.binding {
		return nil
	}
	reader := *m
	reader.metadata = nil
	reader.metadataCurrent = nil
	reader.journey = "overview"
	reader.service = ""
	err := msg.Loaded.Err
	if err == nil {
		err = reader.applyLoaded(msg.Loaded)
	}
	p.finish(msg.Serial, now, 5*time.Second, err == nil)
	if err != nil {
		p.RetentionAllowed = observationRetentionAllowed(err)
		if !p.RetentionAllowed {
			m.observationForegroundSelection = observationSelection{}
		}
	}
	m.setObservation(msg.Scope, p)
	if err != nil {
		if msg.Loaded.Err == nil {
			m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
		}
		if msg.Scope == m.observationScope() {
			m.markPageStale()
			m.markFormReadFailed()
			if m.journey == "config" && m.configTab == 1 {
				m.configHistory.Stale = true
			}
		}
		return nil
	}
	m.setObservationPreview(msg.Scope, msg.Loaded)
	// Publish only to an exact already-admitted Stack selection. A retained paging
	// session or a concurrent foreground owner remains untouched.
	retainedPaging := len(m.services.seenCursors) > 0 || p.Pending != nil && p.Pending.Cursor != nil
	if m.journey == "overview" && m.focus == 1 && m.navigationLevel() < 3 && !m.navigationTask() && !m.navigationTaskOpen && m.current(msg.Ticket) && msg.Scope == m.observationScope() && !retainedPaging && !m.loading {
		selected, offset := m.foregroundObservationSelection(msg.Ticket)
		m.services = reader.services
		m.acceptPageSelection(msg.Ticket)
		m.overviewObservedAt = now
		m.errorText = ""
		p.Displayed = now
		m.setObservation(msg.Scope, p)
		m.restoreObservationSelection(selected, offset)
		m.observationForegroundSelection = observationSelection{}
	}

	return nil
}

// Typed presentation state is scoped admission, never inferred from a label.
func (m operatorModel) observationRetained(now time.Time) bool {
	if !m.pageSelectionCurrent() {
		return false
	}
	p := m.observations[m.observationScope()]
	return m.observationPaged() || m.observationHasUnpublishedPreview() || m.observationPageStale() || m.pageSelectionExpired(now) || p.Failures > 0 || !p.Observed.IsZero() && now.Sub(p.Observed) > 2*m.observationInterval() || m.formReadFailed()
}

func (m *operatorModel) observationGate(scope observationScope) chan struct{} {
	if m.observationGates == nil {
		m.observationGates = map[observationScope]chan struct{}{}
	}
	gate := m.observationGates[scope]
	if gate == nil {
		for k, g := range m.observationGates {
			if k != scope && !m.keepObservation(k) && len(g) == 0 {
				delete(m.observationGates, k)
			}
		}
		if len(m.observationGates) >= 32 {
			if m.observationOverflowGate == nil {
				m.observationOverflowGate = make(chan struct{}, 1)
			}
			return m.observationOverflowGate
		}
		gate = make(chan struct{}, 1)
		m.observationGates[scope] = gate
	}
	return gate
}
func (m *operatorModel) acceptObservation(msg operatorObserved, now time.Time) tea.Cmd {
	before, owned := m.observations[msg.Scope]
	owned = owned && before.InFlight && before.Serial == msg.Serial
	command := m.acceptObservationResult(msg, now)
	if owned && !msg.Settlement {
		if cancel := m.observationCancels[msg.Scope]; cancel != nil {
			cancel()
			delete(m.observationCancels, msg.Scope)
		}
	}
	p, ok := m.observations[msg.Scope]
	if ok && !p.InFlight && p.Pending != nil {
		pending := p.Pending
		p.Pending = nil
		m.setObservation(msg.Scope, p)
		if msg.Scope == m.observationScope() && m.current(pending.Ticket) && !m.loading && (!m.navigationTask() || m.ownsServiceShortcutRead(pending)) {
			if m.journey == "config" && m.configTab == 1 {
				return tea.Batch(command, m.loadConfigHistory(pending.Cursor))
			}
			return tea.Batch(command, m.load(pending.Cursor))
		}
	}
	return command
}

func (m *operatorModel) cancelObservation() {
	if cancel := m.observationCancels[m.observationScope()]; cancel != nil {
		cancel()
	}
}

func (m operatorModel) keepObservation(scope observationScope) bool {
	if scope == m.observationScope() {
		return true
	}
	saved, ok := m.pageSelections["overview"]
	return ok && scope.Journey == "overview" && scope.Selection == saved && saved.Epoch == m.epoch && saved.Binding == m.binding
}
func (m *operatorModel) applyObservationLoaded(msg operatorLoaded) error {
	if history, ok := msg.Data.(operatorConfigHistoryLoaded); ok {
		candidate := *m
		candidate.errorText = ""
		candidate.configHistory.Revisions = append([]api.OperatorConfigRevision(nil), m.configHistory.Revisions...)
		candidate.acceptConfigHistoryLoaded(history)
		if candidate.configHistory.Stale || candidate.errorText != "" {
			return &api.OperatorError{Stage: "response"}
		}
		m.configHistory = candidate.configHistory
		m.errorText = ""
		return nil
	}
	return m.applyLoaded(msg)
}

// Rendering may retain only a prior successful observation under an unchanged
// scope and a failure that does not revoke that observation's read admission.
// This never clears formReadFailed or grants a mutation/continuation capability.
func observationRetentionAllowed(err error) bool {
	var transport *api.OperatorError
	if errors.As(err, &transport) {
		if transport.Stage == "context" || transport.Status == 401 || transport.Status == 403 {
			return false
		}
		if transport.Stage == "transport" || transport.Status >= 500 {
			return true
		}
	}
	var public *api.OperatorPublicError
	if errors.As(err, &public) {
		switch public.Code {
		case "source_unavailable", "source_corrupt", "storage_unavailable", "snapshot_expired", "source_replaced":
			return true
		}
	}
	return false
}
func (m operatorModel) observationCanRenderRetained() bool {
	p := m.observations[m.observationScope()]
	return m.pageSelectionCurrent() && p.Failures > 0 && p.RetentionAllowed && !p.Observed.IsZero()
}
func (m operatorModel) observationDisplayBlocked() bool {
	p := m.observations[m.observationScope()]
	return p.Failures > 0 && !p.RetentionAllowed
}

func operatorObservationReceivedError(msg operatorObserved) error {
	result := msg.Loaded.Err
	switch read := msg.Loaded.Data.(type) {
	case operatorActionsRead:
		result = errors.Join(result, read.DeclaredError)
	case operatorOverviewRead:
		for _, observation := range read.Metadata {
			result = errors.Join(result, observation.Err)
		}
	case operatorGraphRead:
		for _, observation := range read.Metadata {
			result = errors.Join(result, observation.Err)
		}
	case operatorMetadataRead:
		result = errors.Join(result, read.Observation.Err)
	}
	return result
}

func (m operatorModel) observationHasUnpublishedPreview() bool {
	p := m.observations[m.observationScope()]
	_, ok := m.observationPreviews[m.observationScope()]
	return ok && m.pageSelectionCurrent() && !p.Displayed.IsZero() && p.Observed.After(p.Displayed)
}

func (m operatorModel) observationPageStale() bool {
	switch m.journey {
	case "overview":
		return m.services.Stale
	case "graph":
		return m.graph.Stale
	case "variables":
		return m.variables.Stale
	case "endpoints":
		return m.endpoints.Stale
	case "health_history":
		return m.health.Stale
	case "history":
		return m.history.Stale
	case "inbox":
		return m.inbox.Stale
	case "queue":
		return m.queue.Stale
	case "audit":
		return m.audit.Stale
	case "logs":
		return m.logs.Stale
	case "recovery":
		return m.recoveryHistory.Stale
	case "service_access":
		return m.serviceSecurity.Stale
	case "security":
		return m.security.Stale
	case "mcp":
		return m.mcp.Stale
	case "network":
		return m.network.Stale
	case "installed":
		return m.installed.Stale
	case "routes":
		return m.routes.Stale
	case "telemetry":
		return m.telemetry.Stale
	case "service_secrets":
		return m.serviceBroker.Stale
	case "secrets_broker":
		return m.secretsBroker.Stale
	case "catalog":
		return m.catalog.Stale
	case "instances":
		return m.instances.Stale
	case "config":
		if m.configTab == 1 {
			return m.configHistory.Stale
		}
	}
	return m.formReadFailed()
}

func (m operatorModel) observationTime() time.Time {
	if m.observationClock != nil {
		return m.observationClock()
	}
	return time.Now()
}

func (m operatorModel) observationOverlay() bool {
	return m.helpOpen || m.settingsOpen || m.palette != nil || m.discardQuitReview
}
