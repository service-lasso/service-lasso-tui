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
	Serial                               uint64
	HeaderOnly                           bool
	Header                               *api.OperatorDetail
	HeaderError                          string
	RuntimeAt                            time.Time
	LogsLoaded                           bool
	Definition, Generation, ModelEpoch   string
	Receipt                              time.Time
	Failures                             int
	Ticket                               operatorTicket
	Service                              string
	Due                                  time.Time
	InFlight                             bool
	Logs                                 []api.OperatorLogRow
	Runtime                              *api.OperatorStackServiceRuntime
	Checks                               *api.OperatorServiceChecks
	LogsError, RuntimeError, ChecksError string
}
type operatorWorkspaceTick struct {
	Ticket  operatorTicket
	Service string
}

type operatorWorkspaceLoaded struct {
	Serial  uint64
	Ticket  operatorTicket `json:"-"`
	Service string
	Value   operatorWorkspace `json:"-"`
	Err     error             `json:"-"`
}

func (m operatorModel) workspaceService() string {
	if m.navigationLevel() == 2 && m.service != "" && m.pageSelectionCurrent() && !m.formReadFailed() && (m.journey != "detail" || m.detailTab == 0) {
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
	headerOnly := m.navigationLevel() == 2 && m.journey != "detail"
	if service == "" || m.client == nil || m.ctx == nil || m.discovery == nil || !m.binding.Valid() || m.loading || m.bootInFlight || m.observationOverlay() || m.navigationLevel() >= 3 {
		return nil
	}
	previous := m.workspace
	if previous.InFlight {
		return nil
	}
	ticket := m.ticket()
	if m.workspaceTicketCurrent(previous.Ticket, previous.HeaderOnly) && previous.Serial == m.workspaceSequence && previous.Service == service && now.Before(previous.Due) {
		return nil
	}
	m.workspace = previous
	if !m.workspaceTicketCurrent(previous.Ticket, previous.HeaderOnly) || previous.Service != service || previous.Serial != m.workspaceSequence {
		m.workspace = operatorWorkspace{Ticket: ticket, Service: service}
	}
	m.workspace.Ticket = ticket
	if !headerOnly {
		summary := m.workspaceSummary()
		m.workspace.Definition, m.workspace.Generation, m.workspace.ModelEpoch = summary.DefinitionRevision, summary.Generation, summary.ModelEpoch
	}
	m.workspace.HeaderOnly = headerOnly
	m.workspaceSequence++
	serial := m.workspaceSequence
	m.workspace.Serial = serial
	m.workspace.Due = now.Add(2 * time.Second)
	m.workspace.InFlight = true
	client, parent := m.client, m.ctx
	logsAllowed, _ := operatorReadAdmission(m.discovery, "logs")
	source := m.workspaceSummary()
	overview := m.journey == "detail" && m.detailTab == 0
	headerAllowed, headerCode := operatorReadAdmission(m.discovery, "detail")
	cachedRuntime, cachedChecks := m.workspaceCachedFacts(now)
	cachedRuntimeAt := now
	if row, ok := m.stackRuntime.rows[service]; ok && cachedRuntime != nil {
		cachedRuntimeAt = row.receipt
	}
	ctx, cancel := context.WithTimeout(parent, 3*time.Second)
	m.workspaceCancel = cancel
	return func() tea.Msg {
		defer cancel()
		result := operatorWorkspaceLoaded{Serial: serial, Ticket: ticket, Service: service, Value: operatorWorkspace{Serial: serial, Ticket: ticket, Service: service}}
		v := &result.Value
		v.HeaderOnly = headerOnly
		v.Definition, v.Generation, v.ModelEpoch = source.DefinitionRevision, source.Generation, source.ModelEpoch
		if result.Err = operatorSameContext(ctx, client, ticket.Binding); result.Err != nil {
			v.LogsError = api.SafeError(result.Err)
			v.HeaderError = api.SafeError(result.Err)
			return result
		}

		if headerOnly {
			if !headerAllowed {
				v.HeaderError = api.OperatorMessage(headerCode)
				result.Err = &api.OperatorPublicError{Code: headerCode}
			} else {
				detail, err := client.OperatorDetail(ctx, service)
				if err != nil {
					v.HeaderError = api.SafeError(err)
					result.Err = err
				} else {
					v.Header = &detail
					v.Definition, v.Generation, v.ModelEpoch = detail.Summary.DefinitionRevision, detail.Summary.Generation, detail.Summary.ModelEpoch
					if workspaceRuntimeRetained(previous, ticket, detail.Summary, now) {
						v.Runtime = previous.Runtime
						v.RuntimeAt = previous.RuntimeAt
						if v.RuntimeAt.IsZero() {
							v.RuntimeAt = previous.Receipt
						}
					}
				}
			}
		}
		if !headerOnly && logsAllowed {
			page, err := client.OperatorSearchLogs(ctx, service, "combined", "", nil)
			if err == nil {
				v.LogsLoaded = true
				v.Logs = append([]api.OperatorLogRow(nil), page.Rows[max(0, len(page.Rows)-3):]...)
			} else {
				v.LogsError = api.SafeError(err)
				result.Err = errors.Join(result.Err, err)
			}
		} else if !headerOnly {
			v.LogsError = "Logs unavailable for this actor"
		}
		if overview {
			runtime, err := api.OperatorStackRuntimeFrame{}, error(nil)
			if cachedRuntime != nil {
				runtime.Rows = []api.OperatorStackServiceRuntime{*cachedRuntime}
			} else {
				runtime, err = client.OperatorStackRuntime(ctx, []string{service})
			}
			if err == nil && len(runtime.Rows) == 1 {
				v.Runtime = &runtime.Rows[0]
				v.RuntimeAt = now
				if cachedRuntime != nil {
					v.RuntimeAt = cachedRuntimeAt
				}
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
			result.Value = operatorWorkspace{HeaderOnly: headerOnly, HeaderError: api.SafeError(err), Ticket: ticket, Service: service, Definition: source.DefinitionRevision, Generation: source.Generation, ModelEpoch: source.ModelEpoch, LogsError: api.SafeError(err), RuntimeError: api.SafeError(err), ChecksError: api.SafeError(err)}
		}
		return result
	}
}
func (m *operatorModel) acceptWorkspace(msg operatorWorkspaceLoaded) bool {
	if !m.workspace.InFlight || m.workspace.Ticket != msg.Ticket || m.workspace.Service != msg.Service || m.workspace.Serial != msg.Serial {
		return false
	}
	if m.workspaceCancel != nil {
		m.workspaceCancel()
		m.workspaceCancel = nil
	}
	m.workspace.InFlight = false
	if msg.Serial != m.workspaceSequence || !m.workspaceTicketCurrent(msg.Ticket, m.workspace.HeaderOnly) || m.workspaceService() != msg.Service || m.observationOverlay() || m.navigationLevel() >= 3 {
		m.workspace = operatorWorkspace{}
		return true
	}
	if msg.Value.HeaderOnly && (msg.Value.Header == nil && msg.Value.HeaderError == "" || msg.Value.Header != nil && (!msg.Value.Header.Valid() || msg.Value.Header.Summary.ServiceID != msg.Service)) {
		err := &api.OperatorError{Stage: "response"}
		m.receivedFailures = append(m.receivedFailures, operatorReceivedFailure{Message: msg, Err: err})
		msg.Err = err
		msg.Value = operatorWorkspace{HeaderOnly: true, HeaderError: api.SafeError(err), Ticket: msg.Ticket, Service: msg.Service}
	}
	failures := m.workspace.Failures
	source := m.workspaceSummary()
	if !msg.Value.HeaderOnly && (msg.Value.Definition != source.DefinitionRevision || msg.Value.Generation != source.Generation || msg.Value.ModelEpoch != source.ModelEpoch) {
		m.workspace = operatorWorkspace{}
		return true
	}
	msg.Value.Serial = msg.Serial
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
	return true
}
func (m operatorModel) currentWorkspace() operatorWorkspace {
	source := m.workspaceSummary()
	if m.workspace.Serial != m.workspaceSequence || !m.workspaceTicketCurrent(m.workspace.Ticket, m.workspace.HeaderOnly) || m.workspace.Service != m.workspaceService() || !m.workspace.HeaderOnly && (m.workspace.Definition != source.DefinitionRevision || m.workspace.Generation != source.Generation || m.workspace.ModelEpoch != source.ModelEpoch) {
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
	case tea.KeyMsg:
		ready = m.stackLogsDock && (m.workspace.Service != m.workspaceService() || m.workspace.Ticket != m.ticket())
	}
	if !ready || m.workspaceService() == "" || m.workspace.InFlight || m.client == nil || m.ctx == nil || m.discovery == nil || !m.binding.Valid() {
		return nil
	}
	ticket, service := m.ticket(), m.workspaceService()
	return tea.Tick(time.Millisecond, func(time.Time) tea.Msg { return operatorWorkspaceTick{ticket, service} })
}

func (m operatorModel) nextWorkspaceTick() tea.Cmd {
	if m.workspaceService() == "" || !m.workspaceTicketCurrent(m.workspace.Ticket, m.workspace.HeaderOnly) {
		return nil
	}
	ticket, service := m.ticket(), m.workspaceService()
	delay := max(time.Millisecond, m.workspace.Due.Sub(m.observationTime()))
	return tea.Tick(delay, func(time.Time) tea.Msg { return operatorWorkspaceTick{ticket, service} })
}
func (m operatorModel) workspaceCachedFacts(now time.Time) (*api.OperatorStackServiceRuntime, *api.OperatorServiceChecks) {
	if m.detail == nil || m.detail.Summary.ServiceID != m.service {
		return nil, nil
	}
	service := m.detail.Summary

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
	return runtime, checks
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

func workspaceRuntimeRetained(previous operatorWorkspace, ticket operatorTicket, summary api.OperatorService, now time.Time) bool {
	at := previous.RuntimeAt
	if at.IsZero() {
		at = previous.Receipt
	}
	return previous.Runtime != nil && previous.Ticket.Connection == ticket.Connection && previous.Ticket.Binding == ticket.Binding && previous.Service == summary.ServiceID && previous.Definition == summary.DefinitionRevision && previous.Generation == summary.Generation && previous.ModelEpoch == summary.ModelEpoch && !at.IsZero() && !now.Before(at) && now.Sub(at) <= 15*time.Second
}

func (m operatorModel) workspaceTicketCurrent(ticket operatorTicket, headerOnly bool) bool {
	current := m.ticket()
	if headerOnly {
		ticket.Request = 0
		current.Request = 0
	}
	return ticket == current
}
func (m *operatorModel) retireWorkspaceRead() {
	m.workspaceSequence++
	m.workspace.Due = time.Time{}
	if m.workspaceCancel != nil {
		m.workspaceCancel()
	}
}
func (m *operatorModel) retireHiddenWorkspaceRead() {
	if !m.workspace.InFlight || m.workspace.Serial != m.workspaceSequence {
		return
	}
	if m.observationOverlay() || m.navigationLevel() >= 3 || m.workspaceService() != m.workspace.Service || !m.workspaceTicketCurrent(m.workspace.Ticket, m.workspace.HeaderOnly) {
		m.retireWorkspaceRead()
	}
}

func (m operatorModel) workspaceHeaderSummary() (api.OperatorService, bool) {
	value := m.currentWorkspace()
	now := m.observationTime()
	if !value.HeaderOnly || value.Header == nil || value.HeaderError != "" || value.Header.Summary.ServiceID != m.service || value.Receipt.IsZero() || now.Before(value.Receipt) || now.Sub(value.Receipt) > 2*time.Second {
		return api.OperatorService{}, false
	}
	return value.Header.Summary, true
}
