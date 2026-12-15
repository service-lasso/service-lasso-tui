package app

import (
	"errors"
	"fmt"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func (m operatorModel) observationScope() observationScope {
	return observationScope{m.pageSelection(), m.journey}
}
func (m operatorModel) observationInterval() time.Duration {
	return observationCadence(m.journey, m.service != "" && operatorJourneyNeedsService(m.journey))
}
func (m *operatorModel) setObservation(scope observationScope, p observationPoll) {
	next := make(map[observationScope]observationPoll, len(m.observations)+1)
	for k, v := range m.observations {
		if k.Selection.Epoch == m.epoch && k.Selection.Binding == m.binding {
			next[k] = v
		}
	}
	next[scope] = p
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
	if m.client == nil || m.ctx == nil || m.discovery == nil || m.bootInFlight || m.loading || m.navigationTask() || m.terminal != nil || m.draft.Dirty || m.draft.Sent || m.draft.Retired || m.draft.Preview != nil {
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
	allowed, _ := operatorReadAdmission(m.discovery, m.journey)
	return allowed
}
func (m *operatorModel) observeVisible(now time.Time) tea.Cmd {
	if !m.observationEligible() {
		return nil
	}
	scope := m.observationScope()
	p := m.observations[scope]
	serial, ok := p.begin(now, m.observationInterval(), true, false)
	if !ok {
		return nil
	}
	// load owns a foreground request, so create its command on an isolated value.
	// Do not cancel a foreground owner or expose its loading flag to keyboard code.
	reader := *m
	reader.cancel = nil
	reader.observations = nil
	reader.request--
	command := reader.load(nil)
	if command == nil {
		return nil
	}
	ticket := m.ticket()
	binding, client, ctx := m.binding, m.client, m.ctx
	m.setObservation(scope, p)
	return func() tea.Msg {
		result := operatorObserved{Scope: scope, Ticket: ticket, Serial: serial}
		before, err := client.OperatorContext(ctx)
		if err != nil || before != binding {
			result.Loaded = operatorLoaded{Ticket: ticket, Err: errors.Join(&api.OperatorError{Stage: "context"}, err)}
			return result
		}
		result.Loaded = command().(operatorLoaded)
		if result.Loaded.Err == nil {
			after, err := client.OperatorContext(ctx)
			if err != nil || after != binding {
				result.Loaded.Err = errors.Join(&api.OperatorError{Stage: "context"}, err)
			}
		}
		return result
	}
}
func (m *operatorModel) acceptObservation(msg operatorObserved, now time.Time) tea.Cmd {
	if msg.Settlement {
		return m.acceptSettlementStack(msg, now)
	}
	p, ok := m.observations[msg.Scope]
	if !ok || !p.InFlight || p.Serial != msg.Serial {
		return nil
	}
	// A read may finish after navigation or a foreground refresh. Release its slot
	// but never publish bytes into a different selection or active editor.
	if !m.current(msg.Ticket) || m.loading || m.navigationTask() || m.terminal != nil {
		p.InFlight = false
		p.Due = now
		m.setObservation(msg.Scope, p)
		return nil
	}
	if m.observationPaged() {
		err := msg.Loaded.Err
		if err == nil {
			validator := *m
			validator.metadata = nil
			validator.metadataCurrent = nil
			err = validator.applyLoaded(msg.Loaded)
		}
		p.finish(msg.Serial, now, m.observationInterval(), err == nil)
		m.setObservation(msg.Scope, p)
		if err == nil {
			m.setObservationPreview(msg.Scope, msg.Loaded)
		} else {
			m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
			m.adminReadFailed(err)
		}
		return nil
	}
	err := msg.Loaded.Err
	selected := ""
	if m.journey == "overview" {
		rows := m.overviewServices()
		if m.row >= 0 && m.row < len(rows) {
			selected = rows[m.row].ServiceID
		}
	}
	if err == nil {
		err = m.applyLoaded(msg.Loaded)
	}
	p.finish(msg.Serial, now, m.observationInterval(), err == nil)
	m.setObservation(msg.Scope, p)
	if err != nil {
		m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
		m.adminReadFailed(err)
		m.markPageStale()
		m.markFormReadFailed()
		return nil
	}
	p.Displayed = now
	m.setObservation(msg.Scope, p)
	m.acceptPageSelection(msg.Ticket)
	m.errorText = ""
	if m.journey == "overview" {
		m.overviewObservedAt = now
		for i, row := range m.overviewServices() {
			if row.ServiceID == selected {
				m.row = i
				break
			}
		}
	}
	m.clampJourneyPosition()
	if read, ok := msg.Loaded.Data.(operatorOverviewRead); ok {
		return tea.Batch(m.refreshStackChecks(read, msg.Ticket, true), m.refreshStackRuntime(read, msg.Ticket, true))
	}
	return nil
}
func (m operatorModel) observationStatus(now time.Time) string {
	if m.journey == "overview" && m.overviewPaused {
		return "paused · Space resume"
	}
	if m.observationPaged() {
		p := m.observations[m.observationScope()]
		age := p.Displayed
		if age.IsZero() {
			age = p.Observed
		}
		return fmt.Sprintf("%s · retained pages %ds", p.status(now, m.observationInterval()), observationAge(now, age))
	}
	p := m.observations[m.observationScope()]
	if m.journey == "logs" && m.followLogsCurrent() && p.Failures == 0 {
		return "● live 2s"
	}
	if !p.Observed.IsZero() || p.Failures > 0 {
		return p.status(now, m.observationInterval())
	}
	if m.errorText != "" {
		return "✕ offline"
	}
	if m.discovery == nil || m.loading {
		return "connecting"
	}
	if m.pageSelectionCurrent() {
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
		p.Due = now.Add(m.observationInterval())
	} else {
		p.Serial++
		p.InFlight = true
		p.finish(p.Serial, now, m.observationInterval(), false)
	}
	m.setObservation(scope, p)
}

func (m *operatorModel) setObservationPreview(scope observationScope, loaded operatorLoaded) {
	previews := make(map[observationScope]operatorLoaded, len(m.observationPreviews)+1)
	for k, v := range m.observationPreviews {
		if k.Selection.Epoch == m.epoch && k.Selection.Binding == m.binding {
			previews[k] = v
		}
	}
	previews[scope] = loaded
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
	reader.cancel = nil
	reader.observations = nil
	reader.request--
	allowed, _ := operatorReadAdmission(reader.discovery, "overview")
	if !allowed {
		return nil
	}
	scope := reader.observationScope()
	p := m.observations[scope]
	if p.InFlight {
		return nil
	}
	serial, _ := p.begin(now, 5*time.Second, true, true)
	command := reader.load(nil)
	if command == nil {
		return nil
	}
	m.observationSettledID = m.operation.Operation.OperationID
	m.setObservation(scope, p)
	ticket := reader.ticket()
	ticket.Request = m.request
	binding, client, ctx := m.binding, m.client, m.ctx
	return func() tea.Msg {
		result := operatorObserved{Scope: scope, Ticket: ticket, Serial: serial, Settlement: true}
		before, err := client.OperatorContext(ctx)
		if err != nil || before != binding {
			result.Loaded = operatorLoaded{Ticket: ticket, Err: errors.Join(&api.OperatorError{Stage: "context"}, err)}
			return result
		}
		result.Loaded = command().(operatorLoaded)
		if result.Loaded.Err == nil {
			after, err := client.OperatorContext(ctx)
			if err != nil || after != binding {
				result.Loaded.Err = errors.Join(&api.OperatorError{Stage: "context"}, err)
			}
		}
		return result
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
	m.setObservation(msg.Scope, p)
	if err != nil {
		m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg.Loaded, Err: err})
		return nil
	}
	m.setObservationPreview(msg.Scope, msg.Loaded)
	// Publish only to an exact already-admitted Stack selection. A retained paging
	// session or a concurrent foreground owner remains untouched.
	selection, exists := m.pageSelections["overview"]
	if exists && selection == msg.Scope.Selection && len(m.services.seenCursors) == 0 && !(m.journey == "overview" && m.loading) {
		m.services = reader.services
		m.overviewObservedAt = now
	}
	return nil
}

// Typed presentation state is scoped admission, never inferred from a label.
func (m operatorModel) observationRetained(now time.Time) bool {
	if !m.pageSelectionCurrent() {
		return false
	}
	p := m.observations[m.observationScope()]
	return m.observationPaged() || p.Failures > 0 || !p.Observed.IsZero() && now.Sub(p.Observed) > 2*m.observationInterval() || m.formReadFailed()
}
