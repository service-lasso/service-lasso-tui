package app

import (
	"bytes"
	"context"
	"errors"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

var operatorViews = []string{"overview", "detail", "graph", "variables", "endpoints", "lifecycle", "metadata", "config", "setup", "declared_actions", "updates", "health_history", "history", "inbox", "queue", "audit", "logs", "removal", "fleet", "recovery", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "catalog", "register", "instances"}

func operatorJourneyNeedsService(journey string) bool {
	return journey != "overview" && journey != "fleet" && journey != "graph" && journey != "inbox" && journey != "queue" && journey != "audit" && !operatorAdminJourney(journey)
}

// Direct Stack navigation goes through the same selected observation and
// admitted read path as Enter.
func (m operatorModel) stackServiceOpenAvailable() bool {
	return m.focus == 1 && !m.loading && !m.services.Stale && m.services.Snapshot != "" && !m.pageSelectionExpired(time.Now()) && m.pageSelectionCurrent() && m.row >= 0 && m.row < len(m.overviewServices())
}
func (m *operatorModel) openStackService(journey string) tea.Cmd {
	if !m.stackServiceOpenAvailable() {
		return nil
	}
	services := m.overviewServices()
	service := services[m.row].ServiceID
	m.stopLogFollow()
	m.rememberJourneyPosition()
	m.navigationEnter()
	m.invalidate()
	m.service = service
	m.journey = journey
	if journey == "detail" {
		m.detailTab = 0
	}
	m.restoreJourneyPosition()
	return m.load(nil)
}

// openServiceAction enters a service-scoped journey from the current selection.
// On the stack it resolves the selected row; elsewhere it keeps the admitted
// service already in context.
func (m *operatorModel) openServiceAction(journey string) tea.Cmd {
	if m.journey == "overview" {
		return m.openStackService(journey)
	}
	if m.service == "" {
		return nil
	}
	m.stopLogFollow()
	m.rememberJourneyPosition()
	m.invalidate()
	m.journey = journey
	m.restoreJourneyPosition()
	return m.load(nil)
}

func (m operatorModel) Update(message tea.Msg) (tea.Model, tea.Cmd) {
	historyIdentity, historyOffset := "", 0
	if history, ok := message.(operatorConfigHistoryLoaded); ok && m.current(history.Ticket) && m.configTab == 1 {
		historyIdentity, historyOffset = m.foregroundObservationSelection(history.Ticket)
	}
	next, command := m.update(message)
	updated := next.(operatorModel)
	if booted, ok := message.(operatorBooted); ok && booted.Epoch == updated.epoch {
		p := updated.observationBootstrap
		p.Serial++
		p.InFlight = true
		p.finish(p.Serial, time.Now(), time.Second, booted.Err == nil)
		updated.observationBootstrap = p
	}
	if history, ok := message.(operatorConfigHistoryLoaded); ok && updated.current(history.Ticket) && updated.configTab == 1 {
		if history.Err == nil && updated.errorText == "" && !updated.configHistory.Stale {
			updated.acceptPageSelection(history.Ticket)
			updated.restoreObservationSelection(historyIdentity, historyOffset)
			updated.observationForegroundSelection = observationSelection{}
		}
		updated.observedForeground(operatorLoaded{Ticket: history.Ticket, Err: history.Err}, time.Now())
	}
	if loaded, ok := message.(operatorLoaded); ok {
		updated.observedForeground(loaded, time.Now())
	}
	if refresh := updated.observeSettlementStack(time.Now()); refresh != nil {
		command = tea.Batch(command, refresh)
	}

	if updated.navigationTask() {
		if !m.navigationTask() {
			updated.cancelObservation()
		}
		updated.navigationTaskOpen = true
		if !m.navigationTask() {
			updated.navigationTaskOrigin = &operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
		}
	} else if m.navigationTask() && !updated.draft.Sent && !updated.draft.Retired {
		updated.navigationTaskOpen = false
		if updated.reloadShortcutOrigin != nil {
			command = updated.restoreReloadShortcut()
		}
		if origin := m.navigationTaskOrigin; origin != nil && origin.Journey == updated.journey && origin.Service == updated.service {
			updated.row, updated.scroll, updated.detailTab, updated.configTab = origin.Row, origin.Scroll, origin.DetailTab, origin.ConfigTab
		}
		updated.navigationTaskOrigin = nil
	}
	previous := m.terminal
	if previous == nil || updated.terminal == previous && updated.current(previous.attachment.ticket) {
		return updated, command
	}
	updated.terminal = nil
	updated.terminalCleanup = previous
	previous.attachment.retire()
	detach := func() tea.Msg {
		return operatorTerminalDetached{id: previous.id, warning: previous.attachment.detach()}
	}
	if key, ok := message.(tea.KeyMsg); ok && (key.Type == tea.KeyCtrlC || key.String() == "q") && command != nil {
		return updated, tea.Sequence(detach, command)
	}
	return updated, tea.Batch(detach, command)
}

func (m operatorModel) update(message tea.Msg) (tea.Model, tea.Cmd) {
	// Retain the actual original before ticket/context admission can reject it.
	// The record never grants publication, settlement, replay or cancellation.
	var receivedErr error
	switch msg := message.(type) {
	case operatorBooted:
		receivedErr = msg.Err
		if receivedErr == nil {
			receivedErr = msg.Restore.Warning
		}
	case operatorLoaded:
		receivedErr = msg.Err
		switch data := msg.Data.(type) {
		case operatorMetadataRead:
			receivedErr = errors.Join(receivedErr, data.Observation.Err)
		case operatorOverviewRead:
			for _, observation := range data.Metadata {
				receivedErr = errors.Join(receivedErr, observation.Err)
			}
		case operatorGraphRead:
			for _, observation := range data.Metadata {
				receivedErr = errors.Join(receivedErr, observation.Err)
			}
		}
	case operatorObserved:
		receivedErr = operatorObservationReceivedError(msg)
	case operatorChecksLoaded:
		receivedErr = msg.err
	case operatorStackRuntimeLoaded:
		receivedErr = msg.err
	case operatorCatalogPrepared:
		receivedErr = msg.Err
	case operatorCatalogSubmitted:
		receivedErr = msg.Err
	case operatorCatalogReloaded:
		receivedErr = msg.Err
	case operatorConfigHistoryLoaded:
		receivedErr = msg.Err
	case operatorConfigDiffLoaded:
		receivedErr = msg.Err
	case operatorConfigRestorePrepared:
		receivedErr = msg.Err
	case operatorConfigRestoreSubmitted:
		receivedErr = msg.Err
	case operatorConfigReloaded:
		receivedErr = msg.Err
	case operatorRegisterPrepared:
		receivedErr = msg.Err
	case operatorRegisterSubmitted:
		receivedErr = msg.Err
	case operatorRegisterReloaded:
		receivedErr = msg.Err
	case operatorPreviewed:
		receivedErr = msg.Err
	case operatorDraftBinding:
		receivedErr = msg.Err
	case operatorSubmitted:
		receivedErr = msg.Err
	case operatorCancelled:
		receivedErr = msg.Err
	case operatorDirectResult:
		receivedErr = msg.Err
	case operatorPoll:
		receivedErr = msg.Err
	case operatorTerminalRefreshed:
		receivedErr = msg.Err
	}
	if receivedErr != nil {
		m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: message, Err: receivedErr})
	}
	switch msg := message.(type) {
	case tea.WindowSizeMsg:
		m.width = msg.Width
		m.height = msg.Height
		if m.width < 0 {
			m.width = 0
		}
		if m.height < 0 {
			m.height = 0
		}
		if m.terminal != nil {
			command := m.terminalResize()
			return m, command
		}
		if m.draft.SetupReview {
			m.draft.SetupOffset = 0
		}
		if m.declaredReadReview {
			m.declaredReadOffset = 0
		}
	case operatorBooted:
		// Native custody survives browsing/connection epochs and context failures.
		if _, ok := recordOutcome(msg.Restore.Warning); ok {
			m.storageWarning(msg.Restore.Warning)
		}
		if _, already := recordOutcome(msg.Restore.Warning); !already {
			if _, ok := recordOutcome(msg.Err); ok {
				m.storageWarning(msg.Err)
			}
		}
		if msg.Epoch == m.epoch {
			m.bootInFlight = false
		}
		if msg.Epoch != m.epoch {
			return m, nil
		}
		if msg.Err != nil {
			m.pendingNavigation = nil
			m.saved = append([]byte(nil), msg.Restore.Raw...)
			m.errorText = api.SafeError(msg.Err)
			return m, m.nextObservationTick()
		}
		bootstrapTicket, bootstrapProfile := m.ticket(), m.connection
		m.discovery = &msg.Discovery
		m.binding = msg.Context
		restored := msg.Restore
		m.saved = append([]byte(nil), restored.Raw...)
		m.legacyRecord = restored.Legacy
		m.restorationBlocked = restored.Warning != nil
		if restored.Record.Context == m.binding {
			m.operation = restored.Readback
		} else if restored.Readback != nil {
			restored.Warning = &api.OperatorError{Stage: "context"}
		}
		if restored.Warning != nil {
			m.restorationBlocked = true
			m.warning = api.SafeError(restored.Warning)
		}
		if !m.custodyBlocked && restored.Migration != nil && restored.Record.Context == m.binding {
			if err := m.store.replaceRaw(restored.Raw, restored.Migration); err != nil {
				m.storageWarning(err)
			} else {
				m.saved = append([]byte(nil), restored.Migration...)
				m.legacyRecord = false
			}
		}
		cmd := m.load(nil)
		m.bindBootstrapNavigation(bootstrapTicket, bootstrapProfile)
		refresh := m.refreshTerminalState(false)
		next := m.nextPollTick()
		return m, tea.Batch(cmd, refresh, next, m.nextObservationTick())
	case operatorLoaded:
		if !m.current(msg.Ticket) {
			return m, nil
		}
		m.loading = false
		if m.pendingNavigation != nil && !m.pendingNavigationScope(m.pendingNavigation) {
			m.pendingNavigation = nil
		}
		if msg.Err != nil {
			m.pendingLifecycleAction = ""
			m.pendingNavigation = nil
			if m.adminReadFailed(msg.Err) {
				return m, nil
			}
			if m.journey == "logs" && operatorLogsRestartable(msg.Err) {
				if cmd := m.restartLogsFromNewest(msg.Cursor); cmd != nil {
					return m, cmd
				}
			}
			if m.journey == "overview" || m.journey == "graph" || m.journey == "metadata" {
				m.metadataCurrent = nil
			}
			m.errorText = api.SafeError(msg.Err)
			m.markPageStale()
			m.markFormReadFailed()
			return m, nil
		}
		selectedIdentity, selectedOffset := m.foregroundObservationSelection(msg.Ticket)
		if err := m.applyLoaded(msg); err != nil {
			m.pendingLifecycleAction = ""
			m.pendingNavigation = nil
			m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg, Err: err})
			if m.adminReadFailed(err) {
				return m, nil
			}
			if m.journey == "logs" && operatorLogsRestartable(err) {
				if cmd := m.restartLogsFromNewest(msg.Cursor); cmd != nil {
					return m, cmd
				}
			}
			if m.journey == "overview" || m.journey == "graph" || m.journey == "metadata" {
				m.metadataCurrent = nil
			}
			m.errorText = api.SafeError(err)
			m.markPageStale()
			m.markFormReadFailed()
			return m, nil
		}
		m.acceptPageSelection(msg.Ticket)
		if m.journey == "overview" {
			m.overviewObservedAt = time.Now()
		}
		m.restoreObservationSelection(selectedIdentity, selectedOffset)
		m.observationForegroundSelection = observationSelection{}
		m.errorText = ""
		if m.journey == "logs" && m.followLogsCurrent() {
			m.scrollLogsToNewest()
		}
		m.clampJourneyPosition()
		if _, ok := msg.Data.(api.OperatorLifecycleAvailability); ok && m.pendingLifecycleAction != "" && m.lifecycle != nil {
			for index, capability := range m.lifecycle.Capabilities {
				if capability.ID == m.pendingLifecycleAction {
					m.row = index
					m.scroll = index
					break
				}
			}
			m.pendingLifecycleAction = ""
			if m.reloadShortcutOrigin != nil {
				if m.row >= 0 && m.row < len(m.lifecycle.Capabilities) && m.lifecycle.Capabilities[m.row].ID == "service_reload" {
					m.beginEdit()
					if m.draft.Action == "service_reload" && m.draft.Dirty {
						m.reloadShortcutPending = false
						command := m.previewDraft()
						return m, command
					}
				}
				m.warning = "Reload service unavailable in current Core response."
			}
		}
		navigationCommand := m.applyPendingNavigation(msg.Ticket)
		if read, ok := msg.Data.(operatorOverviewRead); ok {
			replace := msg.Cursor == nil
			return m, tea.Batch(navigationCommand, m.refreshStackChecks(read, msg.Ticket, replace), m.refreshStackRuntime(read, msg.Ticket, replace))
		}
	case operatorChecksLoaded:
		m.acceptStackChecks(msg)
	case operatorStackRuntimeLoaded:
		m.acceptStackRuntime(msg)
	case operatorCatalogPrepared:
		m.acceptCatalogPrepared(msg)
	case operatorCatalogSubmitted:
		return m, m.acceptCatalogSubmitted(msg)
	case operatorCatalogReloaded:
		m.acceptCatalogReloaded(msg)
	case operatorConfigHistoryLoaded:
		m.acceptConfigHistoryLoaded(msg)
	case operatorConfigDiffLoaded:
		m.acceptConfigDiffLoaded(msg)
	case operatorConfigRestorePrepared:
		m.acceptConfigRestorePrepared(msg)
	case operatorConfigRestoreSubmitted:
		return m, m.acceptConfigRestoreSubmitted(msg)
	case operatorConfigReloaded:
		m.acceptConfigReloaded(msg)
	case operatorRegisterPrepared:
		m.acceptRegisterPrepared(msg)
	case operatorRegisterSubmitted:
		return m, m.acceptRegisterSubmitted(msg)
	case operatorRegisterReloaded:
		m.acceptRegisterReloaded(msg)
	case operatorPreviewed:
		if !m.current(msg.Ticket) {
			return m, nil
		}
		m.loading = false
		m.fieldErrors = nil
		if msg.Err != nil {
			m.errorText = api.SafeError(msg.Err)
			public, ok := msg.Err.(*api.OperatorPublicError)
			if ok {
				m.fieldErrors = append([]api.OperatorFieldError(nil), public.FieldErrors...)
				if m.draft.Payload != nil && len(m.fieldErrors) > 0 {
					for i, focus := range m.draft.Payload.focuses() {
						if focus.Path == m.fieldErrors[0].Selector {
							m.draft.PayloadIndex = i
							m.showPayloadFocus()
							break
						}
					}
				}
			}
			return m, nil
		}
		m.draft.Preview = &msg.Preview
		m.setEditorText("")
		m.errorText = ""
	case operatorDraftBinding:
		if !m.current(msg.Ticket) || m.draft.Action != msg.Action {
			return m, nil
		}
		m.loading = false
		if !m.draftSelectionCurrent() || msg.Availability.ServiceID != "" && msg.Availability.ServiceID != m.draft.Service {
			m.errorText = api.SafeError(&api.OperatorError{Stage: "context"})
			return m, nil
		}
		if msg.Err != nil {
			m.errorText = api.SafeError(msg.Err)
			return m, nil
		}
		if !msg.Availability.Availability.Available {
			m.errorText = "Current lifecycle mutation binding is unavailable."
			return m, nil
		}
		for _, binding := range msg.Availability.MutationBindings {
			if binding.ActionID == msg.Action && binding.Availability.Available && binding.ExpectedRevision != nil {
				m.draft.Definition = *msg.Availability.DefinitionRevision
				m.draft.Expected = *binding.ExpectedRevision
				m.lifecycle = &msg.Availability
				return m, nil
			}
		}
		m.errorText = "Current action has no mutation revision grant."
	case operatorSubmitted:
		if msg.Epoch != m.epoch || !m.draft.Sent || m.draft.MutationTicket == nil || *m.draft.MutationTicket != msg.Ticket || m.draft.Context != msg.Binding {
			return m, nil
		}
		if m.current(msg.Ticket) {
			m.loading = false
		}
		if msg.Err != nil {
			var failure *api.OperatorSubmissionFailure
			if errors.As(msg.Err, &failure) && failure.Dispatched {
				m.warning = "Submission outcome is UNKNOWN. No operation ID was admitted; do not replay or infer it from a list."
			} else {
				m.draft.Sent = false
				m.draft.Retired = !m.current(msg.Ticket)
				m.errorText = api.SafeError(msg.Err)
			}
			return m, nil
		}
		if msg.Binding != m.binding || m.draft.Preview == nil || msg.Submission.Operation.Scope != m.draft.Preview.Scope || msg.Submission.Operation.ServiceID != m.draft.Preview.ServiceID || msg.Submission.Operation.ActionID != m.draft.Preview.ActionID {
			m.warning = "Submission requires reconciliation under its original trusted context."
			return m, nil
		}
		op := msg.Submission.Operation
		m.terminalRefreshID = ""
		m.terminalRefreshWarning = ""
		m.terminalDetail = nil
		m.terminalRefreshInFlight = false
		m.terminalRefreshSequence++
		m.pollRequest++
		m.pollInFlight = false
		m.cancelInFlight = false
		m.cancelAttempted = false
		m.cancelSequence++
		m.operation = &api.OperatorReadback{Operation: op, Result: msg.Submission.Result}
		raw, err := persistOperator(m.store, msg.Expected, op, msg.Binding)
		if err != nil {
			m.storageWarning(err)
		} else {
			m.saved = raw
			m.legacyRecord = false
		}
		m.draft = operatorDraft{}
		refresh := m.refreshTerminalState(false)
		next := m.nextPollTick()
		return m, tea.Batch(refresh, next)
	case operatorTerminalRefreshed:
		if msg.Err != nil {
			m.terminalRefreshFailures = append(m.terminalRefreshFailures, operatorTerminalRefreshFailure{msg.Epoch, msg.Sequence, msg.Binding, msg.Original, msg.Err})
		}
		if msg.Epoch != m.epoch || !m.terminalRefreshInFlight || msg.Sequence != m.terminalRefreshSequence || m.operation == nil || !m.operation.Operation.CanClear() || !msg.Original.SameRoot(m.operation.Operation) {
			return m, nil
		}
		m.terminalRefreshInFlight = false
		if msg.Binding != m.binding {
			m.terminalRefreshWarning = api.SafeError(&api.OperatorError{Stage: "context"})
			return m, nil
		}
		if msg.Err != nil {
			m.terminalRefreshWarning = api.SafeError(msg.Err)
			return m, nil
		}
		if !msg.Detail.Valid() || msg.Detail.Summary.ServiceID != msg.Original.ServiceID {
			m.terminalRefreshWarning = api.SafeError(&api.OperatorError{Stage: "response"})
			return m, nil
		}
		m.terminalRefreshWarning = ""
		m.terminalDetail = &msg.Detail
		// No replacement of a snapshot row by an unrelated Detail observation.
		if m.current(msg.Ticket) && m.journey == "detail" && m.service == msg.Original.ServiceID {
			m.detail = &msg.Detail
			m.acceptPageSelection(msg.Ticket)
		}
		return m, nil
	case operatorCancelled:
		if msg.Epoch != m.epoch || m.operation == nil || m.operation.Operation.OperationID != msg.ID || !m.cancelInFlight || msg.Sequence != m.cancelSequence {
			return m, nil
		}
		if msg.Binding != m.binding {
			m.warning = api.SafeError(&api.OperatorError{Stage: "context"})
			next := m.nextPollTick()
			return m, next
		}
		m.cancelInFlight = false
		m.warning = ""
		if msg.Dispatched {
			m.cancelAttempted = true
		}
		if msg.Err != nil {
			if msg.Dispatched {
				m.warning = "Cancellation response is UNKNOWN. Retain the original operation; do not repeat cancellation. Read authoritative operation state."
			} else {
				m.errorText = api.SafeError(msg.Err)
			}
		} else {
			m.warning = "Cancellation " + msg.Response.Status + "; authoritative operation readback determines the outcome."
		}
		next := m.nextPollTick()
		return m, next
	case operatorDirectResult:
		if !m.draft.Sent || m.draft.MutationTicket == nil || *m.draft.MutationTicket != msg.Ticket || msg.Binding != m.draft.Context || msg.Ticket.Connection != m.epoch {
			return m, nil
		}
		if m.current(msg.Ticket) {
			m.loading = false
		}
		if msg.Err != nil {
			if msg.Dispatched {
				m.warning = "Mutation response is UNKNOWN. Refresh authoritative state; do not repeat the mutation."
			} else {
				m.draft.Sent = false
				m.draft.Review = false
				m.draft.Retired = !m.current(msg.Ticket)
				m.errorText = api.SafeError(msg.Err)
			}
			return m, nil
		}
		m.draft = operatorDraft{}
		m.invalidate()
		cmd := m.load(nil)
		return m, cmd
	case operatorObservationTick:
		if msg.Epoch != m.epoch || !m.observationScheduled || msg.Serial != m.observationTimer {
			return m, nil
		}
		m.observationScheduled = false
		m.expirePages(msg.At)
		if m.discovery == nil && !m.bootInFlight {
			if _, ok := m.observationBootstrap.begin(msg.At, time.Second, true, false); ok {
				m.bootInFlight = true
				return m, tea.Batch(m.bootstrap(), m.nextObservationTick())
			}
		}
		refresh := m.observeVisible(msg.At)
		return m, tea.Batch(refresh, m.nextObservationTick())
	case operatorObserved:
		return m, m.acceptObservation(msg, time.Now())
	case operatorTick:
		if msg.Epoch != m.epoch || !m.pollScheduled || msg.Sequence != m.pollTimer {
			return m, nil
		}
		m.pollScheduled = false
		m.expirePages(time.Now())
		if m.operation == nil {
			next := m.nextPollTick()
			return m, next
		}
		m.pollRequest++
		m.pollInFlight = true
		sequence := m.pollRequest
		epoch, original, client, ctx, binding := m.epoch, m.operation.Operation, m.client, m.ctx, m.binding
		return m, func() tea.Msg {
			readback, err := readOperatorOwn(ctx, client, binding, original)
			return operatorPoll{Epoch: epoch, ID: original.OperationID, Readback: readback, Err: err, Binding: binding, Sequence: sequence}
		}
	case operatorFollowTick:
		return m.acceptFollowTick(msg)
	case operatorPoll:
		if msg.Epoch != m.epoch || !m.pollInFlight || msg.Sequence != m.pollRequest {
			return m, nil
		}
		m.pollInFlight = false
		if m.operation == nil || m.operation.Operation.OperationID != msg.ID {
			next := m.nextPollTick()
			return m, next
		}
		if msg.Err != nil {
			m.warning = api.SafeError(msg.Err)
			next := m.nextPollTick()
			return m, next
		}
		if msg.Binding != m.binding {
			m.warning = api.SafeError(&api.OperatorError{Stage: "context"})
			next := m.nextPollTick()
			return m, next
		}
		if !msg.Readback.Operation.SameRoot(m.operation.Operation) || msg.Readback.Operation.UpdatedAt < m.operation.Operation.UpdatedAt || m.operation.Operation.CanClear() && msg.Readback.Operation.Outcome == nil {
			m.warning = api.SafeError(&api.OperatorError{Stage: "response"})
			next := m.nextPollTick()
			return m, next
		}
		// Every read replaces the authoritative targets, including a shrink to [];
		// polling never replays an action or guesses an ID from an operation list.
		m.operation = &msg.Readback
		var refresh tea.Cmd
		if msg.Readback.Operation.ActionID == "service_remove_retain_data" {
			// A removed service no longer has a detail projection. Once Core
			// settles success, return to a fresh Services read instead of asking
			// for the deleted service again.
			if msg.Readback.Operation.CanClear() && msg.Readback.Operation.Status == "succeeded" {
				m.terminalRefreshID = msg.Readback.Operation.OperationID
				m.terminalRefreshWarning = ""
				m.stopLogFollow()
				m.service = ""
				if operatorJourneyNeedsService(m.journey) {
					m.journey = "overview"
				}
				m.invalidate()
				refresh = m.load(nil)
			}
		} else {
			refresh = m.refreshTerminalState(false)
		}
		var catalogReload, registerReload tea.Cmd
		if m.catalogInstallOperationID != "" && msg.Readback.Operation.OperationID == m.catalogInstallOperationID && msg.Readback.Operation.CanClear() {
			m.catalogInstallOperationID = ""
			catalogReload = m.reloadCatalogInstall()
		}
		var configReload tea.Cmd
		if m.configHistory.OperationID != "" && msg.Readback.Operation.OperationID == m.configHistory.OperationID && msg.Readback.Operation.CanClear() {
			m.configHistory.OperationID = ""
			if m.journey == "config" {
				configReload = m.reloadConfigHistory()
			}
		}
		if m.registerOperationID != "" && msg.Readback.Operation.OperationID == m.registerOperationID && msg.Readback.Operation.CanClear() {
			m.registerOperationID = ""
			registerReload = m.reloadRegister()
		}
		next := m.nextPollTick()
		return m, tea.Batch(refresh, catalogReload, registerReload, configReload, next)
	case operatorTerminalEvent:
		command := m.acceptTerminalEvent(msg)
		return m, command
	case operatorTerminalPoll:
		if m.terminal == nil || m.terminal.id != msg.id {
			return m, nil
		}
		m.terminal.pollPending, m.terminal.pollDue = false, true
		command := m.terminalNext()
		return m, command
	case operatorTerminalDetached:
		if m.terminalCleanup != nil && m.terminalCleanup.id == msg.id {
			m.terminalCleanup = nil
			if msg.warning != "" {
				m.warning = msg.warning
			}
		}
		return m, nil
	case operatorPinnedReleaseResult:
		return m.acceptPinnedRelease(msg)
	case tea.KeyMsg:
		if m.pendingNavigation != nil && (!m.pendingNavigationScope(m.pendingNavigation) || (!operatorMovementKey(msg) && msg.String() != "enter")) {
			m.pendingNavigation = nil
		}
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
		var ignore bool
		msg, ignore = m.queueLiteralKey(msg)
		if ignore {
			return m, nil
		}
		if m.consumeQuotedPayloadKey(msg) {
			return m, nil
		}
		// Focused task input takes precedence over printable host commands.
		textFocused := m.taskTextFocused()
		// Ctrl+K has no editor-local binding and must not escape to the palette.
		if textFocused && msg.Type == tea.KeyCtrlK {
			return m, nil
		}
		literal := m.navigationLiteralNext
		m.navigationLiteralNext = false
		if !m.helpOpen && msg.Type == tea.KeyCtrlV && (m.navigationTask() || m.palette != nil) {
			if m.palette == nil && m.quotedPayloadInputAllowed() {
				m.draft.LiteralNext = true
			} else {
				m.navigationLiteralNext = true
			}
			return m, nil
		}
		if !msg.Paste && (!literal || msg.Type == tea.KeyCtrlC) && !msg.Alt && (!textFocused || msg.Type == tea.KeyCtrlC) && (msg.Type == tea.KeyCtrlC || msg.Type == tea.KeyCtrlK || msg.Type == tea.KeyRunes && len(msg.Runes) == 1) {
			switch msg.String() {
			case "q", "ctrl+c":
				if msg.String() == "q" && m.draft.Dirty && !m.draft.Sent && !m.draft.Retired {
					m.discardQuitReview = true
					return m, nil
				}
				m.stopLogFollow()
				m.invalidate()
				return m, tea.Quit
			case "?":
				m.helpOpen = !m.helpOpen
				return m, nil
			case ":", "ctrl+k":
				if m.helpOpen {
					m.helpOpen = false
					if m.palette == nil {
						m.openPalette()
					}
					return m, nil
				}
				if m.palette != nil {
					m.palette = nil
				} else {
					m.openPalette()
				}
				return m, nil
			}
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
		if !textFocused && (msg.Type == tea.KeyCtrlK || msg.Type == tea.KeyRunes && !msg.Alt && string(msg.Runes) == ":") {
			m.openPalette()
			return m, nil
		}
		if !textFocused && msg.String() == "?" {
			m.helpOpen = true
			return m, nil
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
		if cmd, handled := m.navigationKey(msg); handled {
			return m, cmd
		}
		if cmd, handled := m.configHistoryKeyScoped(msg); handled {
			return m, cmd
		}
		// Scoped local keys use the exact declaration rendered in the footer.
		switch msg.String() {
		case " ", "F", "f", "n", "w", "e", "/", "C", "c", "x", "r":
			if !m.bindingAllowed(msg.String()) {
				if msg.String() == "n" {
					m.stopLogFollow()
				}
				return m, nil
			}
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
	}
	return m, nil
}
func (m *operatorModel) markPageStale() {
	switch m.journey {
	case "recovery":
		m.recoveryHistory.Stale = true
	case "overview":
		m.services.Stale = true
	case "graph":
		m.graph.Stale = true
	case "variables":
		m.variables.Stale = true
	case "endpoints":
		m.endpoints.Stale = true
	case "health_history":
		m.health.Stale = true
	case "history":
		m.history.Stale = true
	case "inbox":
		m.inbox.Stale = true
	case "queue":
		m.queue.Stale = true
	case "audit":
		m.audit.Stale = true
	case "logs":
		m.logs.Stale = true
	case "secrets_broker":
		m.secretsBroker.Stale = true
	case "catalog":
		m.catalog.Stale = true
	case "register":
		m.registerStale = true
	case "instances":
		m.instances.Stale = true
	}
}
func (m *operatorModel) expirePages(now time.Time) {
	m.services.expire(now)
	m.variables.expire(now)
	m.endpoints.expire(now)
	m.health.expire(now)
	m.history.expire(now)
	m.inbox.expire(now)
	m.queue.expire(now)
	m.audit.expire(now)
	m.logs.expire(now)
	m.security.expire(now)
	m.mcp.expire(now)
	m.network.expire(now)
	m.installed.expire(now)
	m.routes.expire(now)
	m.telemetry.expire(now)
	m.secretsBroker.expire(now)
	m.catalog.expire(now)
	m.instances.expire(now)
	m.recoveryHistory.expire(now)
	if operatorSnapshotExpired(m.graph.Expiry, now) {
		m.graph.Stale = true
	}
}
func (m operatorModel) nextCursor() *string {
	if !m.pageSelectionCurrent() || m.pageSelectionExpired(time.Now()) {
		return nil
	}
	switch m.journey {
	case "overview":
		if !m.services.Stale {
			return m.services.Next
		}
	case "graph":
		if !m.graph.Stale {
			return m.graph.Next
		}
	case "variables":
		if !m.variables.Stale {
			return m.variables.Next
		}
	case "endpoints":
		if !m.endpoints.Stale {
			return m.endpoints.Next
		}
	case "health_history":
		if !m.health.Stale {
			return m.health.Next
		}
	case "history":
		if !m.history.Stale {
			return m.history.Next
		}
	case "inbox":
		if !m.inbox.Stale {
			return m.inbox.Next
		}
	case "queue":
		if !m.queue.Stale {
			return m.queue.Next
		}
	case "audit":
		if !m.audit.Stale {
			return m.audit.Next
		}
	case "recovery":
		if !m.recoveryHistory.Stale {
			return m.recoveryHistory.Next
		}
	case "logs":
		if !m.logs.Stale {
			return m.logs.Next
		}
	case "security":
		if !m.security.Stale {
			return m.security.Next
		}
	case "mcp":
		if !m.mcp.Stale {
			return m.mcp.Next
		}
	case "network":
		if !m.network.Stale {
			return m.network.Next
		}
	case "installed":
		if !m.installed.Stale {
			return m.installed.Next
		}
	case "routes":
		if !m.routes.Stale {
			return m.routes.Next
		}
	case "telemetry":
		if !m.telemetry.Stale {
			return m.telemetry.Next
		}
	case "secrets_broker":
		if !m.secretsBroker.Stale {
			return m.secretsBroker.Next
		}
	case "catalog":
		if !m.catalog.Stale {
			return m.catalog.Next
		}
	case "instances":
		if !m.instances.Stale {
			return m.instances.Next
		}
	}
	return nil
}

// Context cancellation accompanies ticket invalidation, but ticket comparison
// is still required because an already received response can outlive cancel.
func (m *operatorModel) requestContext() context.Context {
	if m.cancel != nil {
		m.cancel()
	}
	ctx, cancel := context.WithCancel(m.ctx)
	m.cancel = cancel
	return ctx
}
func (m *operatorModel) storageWarning(err error) {
	m.custodyBlocked = true
	m.custodyErrors = append(m.custodyErrors, err)
	if outcome, ok := recordOutcome(err); ok {
		m.custodyOutcome = &outcome
		m.custodyWarning = recordJoinedErrors(err).Error()
		if outcome.OriginalKnown && bytes.Equal(m.saved, outcome.Original) {
			switch outcome.PublicationEffect {
			case recordReplacementApplied:
				record, decodeErr := api.DecodeOperatorSavedV3(outcome.Replacement)
				if decodeErr != nil {
					m.custodyErrors = append(m.custodyErrors, decodeErr)
				}
				if decodeErr == nil && record.Context == m.binding && m.operation != nil && record.OperationID == m.operation.Operation.OperationID && record.Matches(m.operation.Operation) {
					m.saved = append([]byte(nil), outcome.Replacement...)
					m.legacyRecord = false
				}
			case recordClearApplied:
				m.saved = nil
			}
		}
		return
	}
	var unresolved *recordPublicationUnresolved
	if errors.As(err, &unresolved) {
		m.custodyWarning = unresolved.Error()
	} else {
		m.custodyWarning = "Local operation record could not be saved or cleared. Retained record requires reconciliation."
	}
}
