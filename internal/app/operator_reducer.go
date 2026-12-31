package app

import (
	"bytes"
	"context"
	"errors"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

var operatorViews = []string{"overview", "detail", "graph", "variables", "endpoints", "lifecycle", "metadata", "config", "setup", "declared_actions", "updates", "health_history", "history", "inbox", "queue", "audit", "logs", "removal", "fleet", "recovery", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "catalog", "register", "instances", "service_access", "service_secrets"}

func operatorJourneyNeedsService(journey string) bool {
	return journey == "service_access" || journey == "service_secrets" || journey != "overview" && journey != "fleet" && journey != "graph" && journey != "inbox" && journey != "queue" && journey != "audit" && !operatorAdminJourney(journey)
}

// Direct Stack navigation goes through the same selected observation and
// admitted read path as Enter.
func (m operatorModel) stackServiceOpenAvailable() bool {
	return m.filteredRowAvailable() && m.focus == 1 && !m.loading && !m.services.Stale && m.services.Snapshot != "" && !m.pageSelectionExpired(time.Now()) && m.pageSelectionCurrent() && m.row >= 0 && m.row < len(m.overviewServices())
}
func (m *operatorModel) openStackService(journey string) tea.Cmd {
	if !m.stackServiceOpenAvailable() {
		return nil
	}
	services := m.overviewServices()
	selected := services[m.row]
	service := selected.ServiceID
	m.stopLogFollow()
	m.rememberJourneyPosition()
	m.navigationEnter()
	m.invalidate()
	m.service = service
	m.retainServiceFrameSummary(selected)
	m.journey = journey
	m.railFocused = false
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
	if _, isKey := message.(tea.KeyMsg); !isKey && m.viewsRailFocusEligible() && ctrlEnterMessage(message) {
		message = tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("ctrl+enter")}
	}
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
		p.finish(p.Serial, updated.observationTime(), time.Second, booted.Err == nil)
		updated.observationBootstrap = p
	}
	if history, ok := message.(operatorConfigHistoryLoaded); ok && updated.current(history.Ticket) && updated.configTab == 1 {
		if history.Err == nil && updated.errorText == "" && !updated.configHistory.Stale {
			updated.acceptPageSelection(history.Ticket)
			updated.restoreObservationSelection(historyIdentity, historyOffset)
			updated.observationForegroundSelection = observationSelection{}
		}
		updated.observedForeground(operatorLoaded{Ticket: history.Ticket, Err: history.Err}, updated.observationTime())
	}
	if loaded, ok := message.(operatorLoaded); ok && !m.hiddenFollowResult(loaded.Ticket) {
		updated.observedForeground(loaded, updated.observationTime())
		if loaded.Err == nil && loaded.Cursor == nil && updated.current(loaded.Ticket) {
			command = tea.Batch(command, updated.initializeLogFollow())
		}
	}
	switch read := message.(type) {
	case operatorLoaded:
		if updated.current(read.Ticket) && read.Err == nil {
			updated.refreshLogMatches()
		}
	case operatorObserved:
		if updated.current(read.Ticket) && read.Loaded.Err == nil {
			updated.refreshLogMatches()
			if !updated.observationPaged() {
				command = tea.Batch(command, updated.initializeLogFollow())
			}
		}
	}
	if refresh := updated.observeSettlementStack(updated.observationTime()); refresh != nil {
		command = tea.Batch(command, refresh)
	}
	if trust := updated.trustFollowUpCommand(message); trust != nil {
		command = tea.Batch(command, trust)
	}

	if updated.navigationTask() {
		if !m.navigationTask() {
			updated.cancelObservation()
		}
		updated.navigationTaskOpen = true
		if !m.navigationTask() && !(updated.listFilterCurrent() && updated.listFilter.Focused) {
			updated.navigationTaskOrigin = &operatorNavigationFrame{m.journey, m.service, m.row, m.scroll, m.detailTab, m.configTab}
		}
	} else if m.navigationTask() && !updated.draft.Sent && !updated.draft.Retired {
		updated.navigationTaskOpen = false
		if updated.reloadShortcutOrigin != nil {
			command = updated.restoreReloadShortcut()
		}
		if origin := m.navigationTaskOrigin; !(m.listFilterCurrent() && m.listFilter.Focused) && !m.logViewer.Active && origin != nil && origin.Journey == updated.journey && origin.Service == updated.service {
			updated.row, updated.scroll, updated.detailTab, updated.configTab = origin.Row, origin.Scroll, origin.DetailTab, origin.ConfigTab
		}
		updated.navigationTaskOrigin = nil
	}
	if updated.listFilterCurrent() {
		updated.selectFilterMatch()
	}
	updated.retireHiddenWorkspaceRead()
	if workspace := updated.scheduleWorkspace(message); workspace != nil {
		command = tea.Batch(command, workspace)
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
		case operatorActionsRead:
			receivedErr = errors.Join(receivedErr, data.DeclaredError)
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
	case operatorActionAvailability:
		receivedErr = errors.Join(msg.Err, msg.RemovalError)
	case operatorObserved:
		receivedErr = operatorObservationReceivedError(msg)
	case operatorWorkspaceLoaded:
		receivedErr = msg.Err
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
	case operatorLogCopyResult:
		if m.current(msg.Ticket) {
			m.logsNotice = "Clipboard request sent (OSC 52)"
			if msg.Err != nil {
				m.logsNotice = "Clipboard request failed"
				m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg, Err: msg.Err})
			}
		}
		return m, nil
	case operatorWorkspaceTick:
		if !m.workspaceTicketCurrent(msg.Ticket, m.navigationLevel() == 2 && m.journey != "detail") || m.workspaceService() != msg.Service {
			return m, nil
		}
		return m, m.refreshWorkspace(m.observationTime())
	case operatorWorkspaceLoaded:
		if m.acceptWorkspace(msg) {
			if command := m.refreshWorkspace(m.observationTime()); command != nil {
				return m, command
			}
			return m, m.nextWorkspaceTick()
		}
		return m, nil
	case operatorActionAvailability:
		return m, m.acceptActionAvailability(msg)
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
		hiddenFollow := m.hiddenFollowResult(msg.Ticket)
		if m.followReadTicket != nil && *m.followReadTicket == msg.Ticket {
			m.followReadTicket = nil
		}
		m.loading = false
		if hiddenFollow {
			return m, nil
		}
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
		if m.serviceShortcutAction != "" {
			m.selectServiceShortcut()
			m.pendingLifecycleAction = ""
			if m.reloadShortcutOrigin != nil {
				return m, m.beginServiceShortcut()
			}
		} else if _, ok := msg.Data.(api.OperatorLifecycleAvailability); ok && m.pendingLifecycleAction != "" && m.lifecycle != nil {
			for index, capability := range m.lifecycle.Capabilities {
				if capability.ID == m.pendingLifecycleAction {
					m.row, m.scroll = index, index
					break
				}
			}
			m.pendingLifecycleAction = ""
		}

		if m.fleetRestart != nil && m.fleetRestart.AwaitingStart {
			return m, m.prepareFleetRestartStart()
		}
		navigationCommand := m.applyPendingNavigation(msg.Ticket)
		if read, ok := msg.Data.(operatorOverviewRead); ok {
			replace := msg.Cursor == nil
			return m, tea.Batch(navigationCommand, m.refreshStackChecks(read, msg.Ticket, replace), m.refreshStackRuntime(read, msg.Ticket, replace))
		}
		if m.service != "" && m.navigationLevel() == 2 {
			return m, tea.Batch(navigationCommand, m.prefetchServiceActions())
		}
		return m, navigationCommand
	case operatorChecksLoaded:
		m.acceptStackChecks(msg)
	case operatorFleetSignalsLoaded:
		m.acceptFleetSignals(msg, m.observationTime())
	case operatorTrustApproved:
		return m.acceptTrustApproval(msg)
	case operatorTrustLoaded:
		if msg.Epoch != m.epoch || msg.Binding != m.binding {
			return m, nil
		}
		if msg.Certificates != nil {
			m.applyTrustCertificates(msg.Certificates)
		}
		if msg.Services != nil {
			m.applyTrustServices(msg.Services)
		}
		return m, nil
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
		if op.ActionID == "config_patch" && m.configWorkspace != nil && m.configWorkspace.Revision == m.draft.Definition && m.configWorkspace.ModelEpoch == m.draft.ConfigModelEpoch && m.configWorkspace.Selection.Epoch == m.draft.ReadConnection && m.configWorkspace.Selection.Service == m.draft.Service && m.configWorkspace.Selection.Binding == m.draft.Context {
			m.configWorkspace = nil
		}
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
		m.recordFleetRestartSubmission(op)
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
		return m, tea.Batch(refresh, m.observeFleetSignals(msg.At, false), m.observeFleetSignals(msg.At, true), m.prefetchServiceActions(), m.nextObservationTick())
	case operatorObserved:
		return m, m.acceptObservation(msg, m.observationTime())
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
		m.recordFleetRestartReadback(msg.Readback.Operation)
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
	case configExternalResult:
		command := m.acceptConfigExternal(msg)
		return m, command
	case tea.KeyMsg:
		if m.pendingNavigation != nil && (!m.pendingNavigationScope(m.pendingNavigation) || (!operatorMovementKey(msg) && msg.String() != "enter")) {
			m.pendingNavigation = nil
		}
		return m.dispatchKey(msg)

	}
	return m, nil
}
func (m *operatorModel) markPageStale() {
	switch m.journey {
	case "service_access":
		m.serviceSecurity.Stale = true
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
	case "service_secrets":
		m.serviceBroker.Stale = true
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
	m.serviceSecurity.expire(now)
	m.serviceBroker.expire(now)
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
	case "service_access":
		if !m.serviceSecurity.Stale {
			return m.serviceSecurity.Next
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
	case "service_secrets":
		if !m.serviceBroker.Stale {
			return m.serviceBroker.Next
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
