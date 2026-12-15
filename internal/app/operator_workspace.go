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
	Ticket                                                          operatorTicket
	Service                                                         string
	Due                                                             time.Time
	InFlight                                                        bool
	Detail                                                          *api.OperatorDetail
	Lifecycle                                                       *api.OperatorLifecycleAvailability
	Logs                                                            []api.OperatorLogRow
	Runtime                                                         *api.OperatorStackServiceRuntime
	Checks                                                          *api.OperatorServiceChecks
	DetailError, ActionsError, LogsError, RuntimeError, ChecksError string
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
	if m.navigationLevel() == 2 && m.service != "" {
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
	detailAllowed, _ := operatorReadAdmission(m.discovery, "detail")
	logsAllowed, _ := operatorReadAdmission(m.discovery, "logs")
	overview := m.journey == "detail" && m.detailTab == 0
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(parent, 3*time.Second)
		defer cancel()
		result := operatorWorkspaceLoaded{Ticket: ticket, Service: service, Value: operatorWorkspace{Ticket: ticket, Service: service}}
		v := &result.Value
		if result.Err = operatorSameContext(ctx, client, ticket.Binding); result.Err != nil {
			return result
		}
		if detailAllowed {
			detail, err := client.OperatorDetail(ctx, service)
			if err == nil {
				v.Detail = &detail
			} else {
				v.DetailError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		} else {
			v.DetailError = "Service detail unavailable"
		}
		if logsAllowed {
			page, err := client.OperatorSearchLogs(ctx, service, "all", "", nil)
			if err == nil {
				v.Logs = append([]api.OperatorLogRow(nil), page.Rows[max(0, len(page.Rows)-3):]...)
			} else {
				v.LogsError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		} else {
			v.LogsError = "Logs unavailable for this actor"
		}
		if overview {
			lifecycle, err := client.OperatorLifecycleAvailability(ctx, service)
			if err == nil {
				v.Lifecycle = &lifecycle
			} else {
				v.ActionsError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
			runtime, err := client.OperatorStackRuntime(ctx, []string{service})
			if err == nil && len(runtime.Rows) == 1 {
				v.Runtime = &runtime.Rows[0]
			} else if err != nil {
				v.RuntimeError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
			checks, err := client.OperatorHealthChecks(ctx, []string{service})
			if err == nil && len(checks.Rows) == 1 {
				v.Checks = &checks.Rows[0]
			} else if err != nil {
				v.ChecksError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		}
		if err := operatorSameContext(ctx, client, ticket.Binding); err != nil {
			result.Err = errors.Join(result.Err, err)
			result.Value = operatorWorkspace{Ticket: ticket, Service: service}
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
	m.workspace = msg.Value
	m.workspace.Due = m.observationTime().Add(2 * time.Second)
	if msg.Err != nil {
		m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg, Err: msg.Err})
	}
}
func (m operatorModel) currentWorkspace() operatorWorkspace {
	if m.workspace.Ticket != m.ticket() || m.workspace.Service != m.workspaceService() {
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
	if !ready || m.workspaceService() == "" || m.workspace.InFlight {
		return nil
	}
	ticket, service := m.ticket(), m.workspaceService()
	return tea.Tick(time.Millisecond, func(time.Time) tea.Msg { return operatorWorkspaceTick{ticket, service} })
}
