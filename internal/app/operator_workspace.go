package app

import (
	"context"
	"errors"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Workspace observations are presentation only. Their ticket cannot create a
// draft, a continuation cursor, or an availability grant for an action.
type operatorWorkspace struct {
	Removal                                            *api.OperatorRemovalForm
	RemovalError                                       string
	LogsLoaded                                         bool
	Definition, Generation, ModelEpoch                 string
	Receipt                                            time.Time
	Failures                                           int
	Ticket                                             operatorTicket
	Service                                            string
	Due                                                time.Time
	InFlight                                           bool
	Lifecycle                                          *api.OperatorLifecycleAvailability
	Logs                                               []api.OperatorLogRow
	Runtime                                            *api.OperatorStackServiceRuntime
	Checks                                             *api.OperatorServiceChecks
	ActionsError, LogsError, RuntimeError, ChecksError string
}
type operatorWorkspaceTick struct {
	Ticket  operatorTicket
	Service string
}

type operatorWorkspaceLoaded struct {
	Ticket  operatorTicket `json:"-"`
	Service string
	Value   operatorWorkspace `json:"-"`
	Err     error             `json:"-"`
}

func (m operatorModel) workspaceService() string {
	if m.navigationLevel() == 2 && m.journey == "detail" && m.detailTab == 0 && m.service != "" && m.pageSelectionCurrent() && !m.formReadFailed() {
		return m.service
	}
	if m.journey == "overview" && m.navigationLevel() == 1 && m.stackLogsDock && m.pageSelectionCurrent() && !m.services.Stale {
		rows := m.overviewServices()
		if m.row >= 0 && m.row < len(rows) {
			return rows[m.row].ServiceID
		}
	}
	return ""
}
func (m *operatorModel) refreshWorkspace(now time.Time) tea.Cmd {
	service := m.workspaceService()
	if service == "" || m.client == nil || m.ctx == nil || m.discovery == nil || !m.binding.Valid() || m.loading || m.observationOverlay() || m.navigationLevel() >= 3 {
		return nil
	}
	previous := m.workspace
	if previous.InFlight {
		return nil
	}
	ticket := m.ticket()
	if previous.Ticket == ticket && previous.Service == service && now.Before(previous.Due) {
		return nil
	}
	m.workspace = previous
	if previous.Ticket != ticket || previous.Service != service {
		m.workspace = operatorWorkspace{Ticket: ticket, Service: service}
	}
	m.workspace.Due = now.Add(2 * time.Second)
	m.workspace.InFlight = true
	client, parent := m.client, m.ctx
	logsAllowed, _ := operatorReadAdmission(m.discovery, "logs")
	source := m.workspaceSummary()
	overview := m.journey == "detail" && m.detailTab == 0
	cachedLifecycle, cachedRuntime, cachedChecks := m.workspaceCachedFacts(now)
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(parent, 3*time.Second)
		defer cancel()
		result := operatorWorkspaceLoaded{Ticket: ticket, Service: service, Value: operatorWorkspace{Ticket: ticket, Service: service}}
		v := &result.Value
		v.Definition, v.Generation, v.ModelEpoch = source.DefinitionRevision, source.Generation, source.ModelEpoch
		if result.Err = operatorSameContext(ctx, client, ticket.Binding); result.Err != nil {
			v.ActionsError, v.RemovalError, v.LogsError = api.SafeError(result.Err), api.SafeError(result.Err), api.SafeError(result.Err)
			return result
		}

		if logsAllowed {
			page, err := client.OperatorSearchLogs(ctx, service, "combined", "", nil)
			if err == nil {
				v.LogsLoaded = true
				v.Logs = append([]api.OperatorLogRow(nil), page.Rows[max(0, len(page.Rows)-3):]...)
			} else {
				v.LogsError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		} else {
			v.LogsError = "Logs unavailable for this actor"
		}
		if overview {
			lifecycle, err := api.OperatorLifecycleAvailability{}, error(nil)
			if cachedLifecycle != nil {
				lifecycle = *cachedLifecycle
			} else {
				lifecycle, err = client.OperatorLifecycleAvailability(ctx, service)
			}
			if err == nil {
				v.Lifecycle = &lifecycle
			} else {
				v.ActionsError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
			removal, removalErr := client.OperatorRemovalForm(ctx, service)
			if removalErr == nil {
				v.Removal = &removal
			} else {
				v.RemovalError = api.SafeError(removalErr)
				result.Err = errors.Join(result.Err, removalErr)
			}
			runtime, err := api.OperatorStackRuntimeFrame{}, error(nil)
			if cachedRuntime != nil {
				runtime.Rows = []api.OperatorStackServiceRuntime{*cachedRuntime}
			} else {
				runtime, err = client.OperatorStackRuntime(ctx, []string{service})
			}
			if err == nil && len(runtime.Rows) == 1 {
				v.Runtime = &runtime.Rows[0]
			} else if err != nil {
				v.RuntimeError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
			checks, err := api.OperatorCheckFrame{}, error(nil)
			if cachedChecks != nil {
				checks.Rows = []api.OperatorServiceChecks{*cachedChecks}
			} else {
				checks, err = client.OperatorHealthChecks(ctx, []string{service})
			}
			if err == nil && len(checks.Rows) == 1 {
				v.Checks = &checks.Rows[0]
			} else if err != nil {
				v.ChecksError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		}
		if err := operatorSameContext(ctx, client, ticket.Binding); err != nil {
			result.Err = errors.Join(result.Err, err)
			result.Value = operatorWorkspace{Ticket: ticket, Service: service, Definition: source.DefinitionRevision, Generation: source.Generation, ModelEpoch: source.ModelEpoch, ActionsError: api.SafeError(err), RemovalError: api.SafeError(err), LogsError: api.SafeError(err), RuntimeError: api.SafeError(err), ChecksError: api.SafeError(err)}
		}
		return result
	}
}
func (m *operatorModel) acceptWorkspace(msg operatorWorkspaceLoaded) {
	if m.workspace.Ticket != msg.Ticket || m.workspace.Service != msg.Service {
		return
	}
	m.workspace.InFlight = false
	if !m.current(msg.Ticket) || m.workspaceService() != msg.Service || m.observationOverlay() || m.navigationLevel() >= 3 {
		m.workspace = operatorWorkspace{}
		return
	}
	failures := m.workspace.Failures
	source := m.workspaceSummary()
	if msg.Value.Definition != source.DefinitionRevision || msg.Value.Generation != source.Generation || msg.Value.ModelEpoch != source.ModelEpoch {
		m.workspace = operatorWorkspace{}
		return
	}
	m.workspace = msg.Value
	m.workspace.Receipt = m.observationTime()
	delay := 2 * time.Second
	if msg.Err != nil {
		m.workspace.Failures = failures + 1
		delay = time.Second
		for i := 1; i < m.workspace.Failures && delay < 15*time.Second; i++ {
			delay *= 2
		}
		delay = min(delay, 15*time.Second)
	}
	m.workspace.Due = m.observationTime().Add(delay)
}
func (m operatorModel) currentWorkspace() operatorWorkspace {
	source := m.workspaceSummary()
	if m.workspace.Ticket != m.ticket() || m.workspace.Service != m.workspaceService() || m.workspace.Definition != source.DefinitionRevision || m.workspace.Generation != source.Generation || m.workspace.ModelEpoch != source.ModelEpoch {
		return operatorWorkspace{}
	}
	return m.workspace
}

func (m *operatorModel) scheduleWorkspace(message tea.Msg) tea.Cmd {
	ready := false
	switch msg := message.(type) {
	case operatorLoaded:
		ready = m.current(msg.Ticket) && msg.Err == nil
	case operatorObserved:
		ready = m.current(msg.Ticket) && msg.Loaded.Err == nil
	}
	if !ready || m.workspaceService() == "" || m.workspace.InFlight || m.client == nil || m.ctx == nil || m.discovery == nil || !m.binding.Valid() {
		return nil
	}
	ticket, service := m.ticket(), m.workspaceService()
	return tea.Tick(time.Millisecond, func(time.Time) tea.Msg { return operatorWorkspaceTick{ticket, service} })
}

func (m operatorModel) nextWorkspaceTick() tea.Cmd {
	if m.workspaceService() == "" || m.workspace.Ticket != m.ticket() {
		return nil
	}
	ticket, service := m.ticket(), m.workspaceService()
	delay := max(time.Millisecond, m.workspace.Due.Sub(m.observationTime()))
	return tea.Tick(delay, func(time.Time) tea.Msg { return operatorWorkspaceTick{ticket, service} })
}
func (m operatorModel) workspaceCachedFacts(now time.Time) (*api.OperatorLifecycleAvailability, *api.OperatorStackServiceRuntime, *api.OperatorServiceChecks) {
	if m.detail == nil || m.detail.Summary.ServiceID != m.service {
		return nil, nil, nil
	}
	service := m.detail.Summary
	var lifecycle *api.OperatorLifecycleAvailability
	if saved, ok := m.pageSelections["lifecycle"]; ok && saved.Epoch == m.epoch && saved.Binding == m.binding && saved.Service == m.service && m.lifecycle != nil && m.lifecycle.ServiceID == m.service && m.lifecycle.DefinitionRevision != nil && *m.lifecycle.DefinitionRevision == service.DefinitionRevision && m.lifecycle.Generation != nil && *m.lifecycle.Generation == service.Generation && m.lifecycle.ModelEpoch != nil && *m.lifecycle.ModelEpoch == service.ModelEpoch {
		failed, denied := m.failedFormSelections["lifecycle"]
		receipt := m.observations[observationScope{Selection: saved, Journey: "lifecycle"}].Observed
		if (!denied || failed != saved) && !receipt.IsZero() && !now.Before(receipt) && now.Sub(receipt) <= 2*time.Second {
			lifecycle = m.lifecycle
		}
	}
	var runtime *api.OperatorStackServiceRuntime
	if row, ok := m.stackRuntime.rows[m.service]; ok && row.matches(service) && row.status == "" && !row.receipt.IsZero() && !now.Before(row.receipt) && now.Sub(row.receipt) <= 15*time.Second {
		value := row.row
		runtime = &value
	}
	var checks *api.OperatorServiceChecks
	if row, ok := m.stackChecks[m.service]; ok && row.matches(service) && row.status == "" && !row.receipt.IsZero() && !now.Before(row.receipt) && now.Sub(row.receipt) <= 15*time.Second {
		value := row.observation
		checks = &value
	}
	return lifecycle, runtime, checks
}

func (m operatorModel) workspaceSummary() api.OperatorService {
	if m.journey == "overview" {
		rows := m.overviewServices()
		if m.row >= 0 && m.row < len(rows) {
			return rows[m.row]
		}
	}
	if m.detail != nil && m.detail.Summary.ServiceID == m.service {
		return m.detail.Summary
	}
	return api.OperatorService{}
}
