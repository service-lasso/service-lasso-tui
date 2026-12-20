package app

import (
	"errors"
	"net/http"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const operatorInstanceNoProfileReason = "no configured connection profile for this instance (add one to the connections file)"

// operatorInstancesRows lists local instances. A nil baseUrl or an instance
// without a matching configured profile is shown with the reason it cannot be
// selected rather than hidden.
func operatorInstancesRows(rows []api.OperatorInstanceRow, connections connectionManager) []string {
	var lines []string
	for _, row := range rows {
		lines = append(lines, row.Name+" ["+row.Status+"]")
		lines = append(lines, "  id: "+row.ID+operatorInstanceEndpoint(row, connections))
		if row.LastSeen != nil {
			lines = append(lines, "  last seen: "+*row.LastSeen)
		}
	}
	return lines
}

const operatorInstanceAmbiguousReason = "more than one connection profile names this instance"

func operatorInstanceEndpoint(row api.OperatorInstanceRow, connections connectionManager) string {
	if row.BaseURL == nil {
		return " · not selectable: no unambiguous loopback endpoint"
	}
	name, matches := operatorInstanceProfile(connections, *row.BaseURL)
	if name == "" {
		if len(matches) > 1 {
			return " · not selectable: " + operatorInstanceAmbiguousReason + " (" + operatorSafeProfileNames(matches) + "); press p to choose one"
		}
		return " · not selectable: " + operatorInstanceNoProfileReason
	}
	if name != "?" {
		return " · " + *row.BaseURL + " · profile " + operatorSafeProfileNames([]string{name})
	}
	return " · " + *row.BaseURL
}

type operatorInstanceConfigurer interface {
	HasInstanceProfile(string) bool
}

type operatorInstanceMatcher interface {
	InstanceProfileMatch(string) (string, []string)
}

// operatorInstanceProfile returns the profile name a switch would use, or ""
// with the ambiguous candidates. Connection managers that only report a
// boolean yield "?" for a usable but unnamed match.
func operatorInstanceProfile(connections connectionManager, baseURL string) (string, []string) {
	if matcher, ok := connections.(operatorInstanceMatcher); ok {
		return matcher.InstanceProfileMatch(baseURL)
	}
	if configurer, ok := connections.(operatorInstanceConfigurer); ok && configurer.HasInstanceProfile(baseURL) {
		return "?", nil
	}
	return "", nil
}

func operatorInstanceConfigured(connections connectionManager, baseURL string) bool {
	name, _ := operatorInstanceProfile(connections, baseURL)
	return name != ""
}

// Profile names are operator metadata; escape them before rendering.
func operatorSafeProfileNames(names []string) string {
	safe := make([]string, 0, len(names))
	for _, name := range names {
		safe = append(safe, operatorText(name))
	}
	return strings.Join(safe, ", ")
}

func operatorInstancesReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Instances sign-in required.", true
		case "permission_denied":
			return "Instances access denied. Local instance discovery requires a local operator.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Instances projection.", true
		case "binding_stale":
			return "Instances snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Instances snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Instances source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Instances sign-in required.", true
		case http.StatusForbidden:
			return "Instances access denied. Local instance discovery requires a local operator.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Instances projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Instances read failed. Press F5/Ctrl+R to retry.", false
}

type operatorInstanceSwitcher interface {
	SwitchInstance(string) (*api.Client, error)
}

// selectInstance switches the session to the selected instance's loopback
// origin. Rows without an endpoint stay visible but are never selectable.
func (m *operatorModel) selectInstance() tea.Cmd {
	if m.focus != 1 || !m.pageSelectionCurrent() || m.instances.Stale {
		return nil
	}
	if m.row < 0 || m.row >= len(m.instances.Rows) {
		return nil
	}
	row := m.instances.Rows[m.row]
	if row.BaseURL == nil {
		m.warning = "This instance has no selectable loopback endpoint. Its status remains informational."
		return nil
	}
	if name, matches := operatorInstanceProfile(m.connections, *row.BaseURL); name == "" {
		if len(matches) > 1 {
			m.warning = "Instance not selectable: " + operatorInstanceAmbiguousReason + " (" + operatorSafeProfileNames(matches) + "). Press Esc to return to the Instances list, then Alt+C to choose the profile you intend."
			return nil
		}
		m.warning = "Instance not selectable: " + operatorInstanceNoProfileReason + "."
		return nil
	}
	if m.draft.Sent || m.custodyBlocked || m.navigationRetainedTaskPending() {
		m.warning = "The original request and storage custody are retained. Connection changes require reconciliation."
		return nil
	}
	switcher, ok := m.connections.(operatorInstanceSwitcher)
	if !ok {
		m.warning = "Session instance switching is unavailable for this connection."
		return nil
	}
	client, err := switcher.SwitchInstance(*row.BaseURL)
	if err != nil {
		m.errorText = api.SafeError(err)
		return nil
	}
	return m.applySessionConnection(client, row.Name)
}

// applySessionConnection resets all bound reads before bootstrapping the newly
// selected in-memory target. The matching configured profile's own credential is
// used by the connection manager and never copied into screen state.
func (m *operatorModel) applySessionConnection(client *api.Client, name string) tea.Cmd {
	m.stopLogFollow()
	m.invalidate()
	m.epoch++
	m.terminalRefreshID = ""
	m.terminalRefreshWarning = ""
	m.terminalDetail = nil
	m.terminalRefreshInFlight = false
	m.terminalRefreshSequence++
	for _, cancel := range m.observationCancels {
		cancel()
	}
	m.observationCancels = nil
	m.observationGates = nil
	m.observationForegroundSelection = observationSelection{}
	m.observationBootstrap = observationPoll{}
	m.observationScheduled = false
	m.observations = nil
	m.observationPreviews = nil
	m.observationSettledID = ""
	m.pollScheduled = false
	m.pollInFlight = false
	m.pollRequest++
	m.cancelInFlight = false
	m.cancelAttempted = false
	m.cancelSequence++
	m.bootInFlight = true
	m.client = client
	m.connection = name
	m.discovery = nil
	m.binding = api.OperatorContext{}
	m.service = ""
	m.journey = "overview"
	m.navigationParent = nil
	m.navigationItem = ""
	m.navigationItemID = ""
	m.navigationTaskOpen = false
	m.navigationInspection = ""
	m.navigationInspectionAction = ""
	m.navigationTasksRetired = false
	m.catalogInstallOperationID = ""
	m.operation = nil
	m.legacyRecord = false
	m.services = operatorPageState[api.OperatorService]{}
	m.graph = operatorGraphState{}
	m.metadataCurrent = nil
	return m.bootstrap()
}

// Configured profiles remain reachable even when Core has no Instances route.
func (m *operatorModel) cycleConfiguredProfile() tea.Cmd {
	if m.journey != "instances" || m.navigationLevel() != 1 {
		return nil
	}
	if m.bootInFlight {
		m.warning = "Connection is loading. Wait for it before switching."
		return nil
	}
	if m.draft.Sent || m.custodyBlocked || m.navigationRetainedTaskPending() {
		m.warning = "The original request and storage custody are retained. Connection changes require reconciliation."
		return nil
	}
	if m.connections == nil {
		return nil
	}
	names := m.connections.Names()
	if len(names) < 2 {
		return nil
	}
	next := 0
	for i, name := range names {
		if name == m.connection {
			next = (i + 1) % len(names)
			break
		}
	}
	client, err := m.connections.Switch(names[next])
	if err != nil {
		m.errorText = api.SafeError(err)
		return nil
	}
	return m.applySessionConnection(client, names[next])
}
