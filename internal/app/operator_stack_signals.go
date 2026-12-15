package app

import (
	"context"
	"fmt"
	"sort"
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const fleetSignalCadence = 5 * time.Second

type fleetSignalState struct {
	epoch                                 uint64
	binding                               api.OperatorContext
	poll                                  observationPoll
	receipt                               time.Time
	inbox                                 api.OperatorPage[api.OperatorInboxRow]
	network                               api.OperatorPage[api.OperatorNetworkRow]
	routes                                api.OperatorPage[api.OperatorRoutesRow]
	broker                                api.OperatorPage[api.OperatorSecretsBrokerRow]
	err, networkErr, routesErr, brokerErr error
}
type operatorFleetSignalsLoaded struct {
	state  fleetSignalState
	stack  bool
	serial uint64
	err    error
}

// Header Inbox and Stack supplements own separate bounded reads. Neither can
// change an Activity/Admin page or cursor, nor supply mutation admission.
func (m *operatorModel) observeFleetSignals(now time.Time, stack bool) tea.Cmd {
	if m.client == nil || m.ctx == nil || m.discovery == nil || !m.binding.Valid() || m.bootInFlight || m.observationOverlay() || m.navigationTask() || m.terminal != nil {
		return nil
	}
	if stack && (m.journey != "overview" || m.overviewPaused || !m.pageSelectionCurrent()) {
		return nil
	}
	allowed, _ := operatorReadAdmission(m.discovery, "inbox")
	if !stack && !allowed {
		m.headerInbox = fleetSignalState{}
		return nil
	}
	owner := &m.headerInbox
	if stack {
		owner = &m.fleetSignals
	}
	if owner.epoch != m.epoch || owner.binding != m.binding {
		*owner = fleetSignalState{epoch: m.epoch, binding: m.binding}
	}
	serial, ok := owner.poll.begin(now, fleetSignalCadence, true, false)
	if !ok {
		return nil
	}
	state := *owner
	state.err = nil
	client, parent := m.client, m.ctx
	return func() tea.Msg {
		ctx, cancel := context.WithTimeout(parent, 4*time.Second)
		defer cancel()
		result := operatorFleetSignalsLoaded{state: state, stack: stack, serial: serial}
		result.err = operatorSameContext(ctx, client, state.binding)
		if result.err != nil {
			return result
		}
		if stack {
			result.state.network, result.state.networkErr = client.OperatorNetwork(ctx, nil)
			result.state.routes, result.state.routesErr = client.OperatorRoutes(ctx, nil)
			result.state.broker, result.state.brokerErr = client.OperatorSecretsBroker(ctx, nil)
		} else {
			result.state.inbox, result.state.err = client.OperatorInbox(ctx, "", "unread", nil)
		}
		result.err = operatorSameContext(ctx, client, state.binding)
		return result
	}
}
func (m *operatorModel) acceptFleetSignals(msg operatorFleetSignalsLoaded, now time.Time) {
	owner := &m.headerInbox
	if msg.stack {
		owner = &m.fleetSignals
	}
	if msg.state.epoch != m.epoch || msg.state.binding != m.binding || owner.epoch != m.epoch || owner.binding != m.binding || !owner.poll.InFlight || owner.poll.Serial != msg.serial {
		return
	}
	poll := owner.poll
	success := msg.err == nil && msg.state.err == nil
	if msg.stack {
		success = msg.err == nil && msg.state.networkErr == nil && msg.state.routesErr == nil && msg.state.brokerErr == nil
	}
	poll.finish(msg.serial, now, fleetSignalCadence, success)
	*owner = msg.state
	owner.poll = poll
	if msg.err == nil {
		owner.receipt = now
	}
	if msg.err != nil {
		owner.err = msg.err
		owner.networkErr = msg.err
		owner.routesErr = msg.err
		owner.brokerErr = msg.err
		owner.inbox = api.OperatorPage[api.OperatorInboxRow]{}
		owner.network = api.OperatorPage[api.OperatorNetworkRow]{}
		owner.routes = api.OperatorPage[api.OperatorRoutesRow]{}
		owner.broker = api.OperatorPage[api.OperatorSecretsBrokerRow]{}
	}
}
func (m operatorModel) fleetSignalCurrent(s fleetSignalState) bool {
	now := m.observationTime()
	return s.epoch == m.epoch && s.binding == m.binding && !s.receipt.IsZero() && !now.Before(s.receipt) && now.Sub(s.receipt) <= 2*fleetSignalCadence
}
func (m operatorModel) fleetInboxLabel() string {
	s := m.headerInbox
	allowed, _ := operatorReadAdmission(m.discovery, "inbox")
	if !allowed {
		return "? visible unread"
	}
	if !m.fleetSignalCurrent(s) || s.err != nil || s.inbox.SnapshotID == "" || operatorSnapshotExpired(s.inbox.ExpiresAt, m.observationTime()) {
		return "? visible unread"
	}
	n := 0
	for _, row := range s.inbox.Rows {
		if row.Visibility == "visible" && row.Status == "unread" {
			n++
		}
	}
	partial := ""
	if s.inbox.NextCursor != nil || s.inbox.Truncated {
		partial = "+"
	}
	return fmt.Sprintf("%d%s visible unread", n, partial)
}

func (m operatorModel) fleetAllocatedLabel() string {
	s := m.fleetSignals
	if !m.fleetSignalCurrent(s) || s.networkErr != nil || s.network.SnapshotID == "" || operatorSnapshotExpired(s.network.ExpiresAt, m.observationTime()) {
		return "unavailable"
	}
	ports := map[int]bool{}
	for _, r := range s.network.Rows {
		if r.Allocated && r.Port != nil {
			ports[*r.Port] = true
		}
	}
	partial := ""
	if s.network.NextCursor != nil || s.network.Truncated {
		partial = "+"
	}
	return fmt.Sprintf("%d%s allocated", len(ports), partial)
}
func (m operatorModel) fleetTraefikProcess() string {
	if !m.pageSelectionCurrent() || m.services.Stale || operatorSnapshotExpired(m.services.Expiry, m.observationTime()) {
		return "process N/R"
	}
	for _, s := range m.services.Rows {
		if s.ServiceID == "@traefik" {
			switch s.Running {
			case "yes":
				return "process up"
			case "no":
				return "process down"
			}
		}
	}
	return "process N/R"
}
func (m operatorModel) fleetPortDetail() string {
	s := m.fleetSignals
	if !m.fleetSignalCurrent(s) || s.networkErr != nil || s.network.SnapshotID == "" || operatorSnapshotExpired(s.network.ExpiresAt, m.observationTime()) {
		return "allocation unavailable"
	}
	ports := map[int]bool{}
	for _, r := range s.network.Rows {
		if r.Allocated && r.Port != nil {
			ports[*r.Port] = true
		}
	}
	values := []int{}
	for p := range ports {
		values = append(values, p)
	}
	sort.Ints(values)
	text := []string{}
	for _, p := range values {
		if len(text) == 3 {
			break
		}
		text = append(text, fmt.Sprint(p))
	}
	scope := ""
	if s.network.NextCursor != nil || s.network.Truncated {
		scope = "+"
	}
	return fmt.Sprintf("%d%s allocated: %s", len(values), scope, strings.Join(text, ","))
}
func (m operatorModel) fleetTraefikLabel() string {
	s := m.fleetSignals
	if !m.fleetSignalCurrent(s) || s.routesErr != nil || s.routes.SnapshotID == "" || operatorSnapshotExpired(s.routes.ExpiresAt, m.observationTime()) {
		return "not reported"
	}
	entries := map[string]bool{}
	for _, r := range s.routes.Rows {
		if r.Traefik != nil {
			for _, e := range r.Traefik.EntryPoints {
				entries[e] = true
			}
		}
	}
	suffix := ""
	if s.routes.NextCursor != nil || s.routes.Truncated {
		suffix = "+"
	}
	return fmt.Sprintf("%d%s intent EP", len(entries), suffix)
}
func (m operatorModel) fleetBrokerLabel() string {
	s := m.fleetSignals
	if !m.fleetSignalCurrent(s) || s.brokerErr != nil || s.broker.SnapshotID == "" || operatorSnapshotExpired(s.broker.ExpiresAt, m.observationTime()) {
		return "unavailable"
	}
	return "read available"
}
func (m operatorModel) stackFavorites(services []api.OperatorService, current bool) string {
	if !current || m.services.Stale || operatorSnapshotExpired(m.services.Expiry, m.observationTime()) {
		return "Favorites · unavailable"
	}
	names := []string{}
	for _, s := range services {
		if m.favoriteLabel(s.ServiceID, s.Generation) == "true" {
			names = append(names, operatorText(s.ServiceID))
		}
	}
	if len(names) == 0 {
		return "Favorites · none observed in listed services"
	}
	return "Favorites · listed: " + strings.Join(names, " · ")
}
func stackUpdateLabel(s api.OperatorService) string {
	switch s.UpdateStatus {
	case "update_available":
		return "yes"
	case "latest", "pinned":
		return "no"
	case "installing":
		return "run"
	case "check_failed", "install_failed":
		return "err"
	default:
		return "?"
	}
}
