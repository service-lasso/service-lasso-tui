package app

import (
	"time"

	tea "github.com/charmbracelet/bubbletea"
)

// Pending input contains only presentation movement and a single read-only Stack
// open. It is never an event queue and cannot carry task or mutation input.
type operatorPendingNavigation struct {
	ticket      operatorTicket
	profile     string
	boot        bool
	favorites   bool
	row, scroll int
	keys        []tea.KeyMsg
	open        bool
	service     string
}

const operatorPendingNavigationLimit = 64

func operatorMovementKey(key tea.KeyMsg) bool {
	switch key.String() {
	case "up", "down", "j", "k", "pgup", "pgdown", "home", "end":
		return true
	}
	return false
}

func (m operatorModel) pendingNavigationScope(p *operatorPendingNavigation) bool {
	return p != nil && p.ticket == m.ticket() && p.profile == m.connection && p.favorites == m.favoritesOnly && p.row == m.row && p.scroll == m.scroll && m.focus == 1 && m.navigationLevel() < 3 && !m.helpOpen && m.palette == nil
}

func (m *operatorModel) deferNavigationKey(key tea.KeyMsg) bool {
	if m.pendingNavigation != nil && !m.pendingNavigationScope(m.pendingNavigation) {
		m.pendingNavigation = nil
	}
	if (!m.loading && !m.bootInFlight) || m.focus != 1 || m.navigationLevel() >= 3 || key.Paste || key.Alt {
		return false
	}
	movement := operatorMovementKey(key)
	open := key.String() == "enter" && m.journey == "overview" && m.navigationLevel() == 1
	if !movement && !open {
		// Every intervening gesture ends the pending intent. Adjacent navigation and
		// globals still run through their normal handlers.
		m.pendingNavigation = nil
		return false
	}
	if m.pendingNavigation != nil && m.pendingNavigation.open {
		return true
	}
	// An admitted page can move immediately; Enter must resolve the identity in
	// the replacement read, since opening now would cancel that read.
	if movement && m.pendingNavigation == nil && m.rowCount() > 0 && m.pageSelectionCurrent() && !m.pageSelectionExpired(time.Now()) {
		return false
	}
	if open && m.pendingNavigation == nil && m.pageSelectionCurrent() && (m.services.Stale || m.pageSelectionExpired(time.Now())) {
		return true
	}
	if m.pendingNavigation == nil {
		m.pendingNavigation = &operatorPendingNavigation{ticket: m.ticket(), profile: m.connection, boot: m.bootInFlight, favorites: m.favoritesOnly, row: m.row, scroll: m.scroll}
	}
	p := m.pendingNavigation
	if open {
		p.open = true
		if len(p.keys) == 0 && m.pageSelectionCurrent() && !m.pageSelectionExpired(time.Now()) {
			services := m.overviewServices()
			if m.row >= 0 && m.row < len(services) {
				p.service = services[m.row].ServiceID
			}
		}
	} else if len(p.keys) < operatorPendingNavigationLimit {
		p.keys = append(p.keys, key)
	}
	return true
}

// Only the same unopened bootstrap can transfer intent to its first read.
func (m *operatorModel) bindBootstrapNavigation(before operatorTicket, profile string) {
	p := m.pendingNavigation
	if p == nil {
		return
	}
	if !p.boot || p.ticket != before || p.profile != profile || p.profile != m.connection || p.favorites != m.favoritesOnly || p.row != m.row || p.scroll != m.scroll || !m.loading || m.journey != "overview" || m.service != "" || m.navigationLevel() != 1 {
		m.pendingNavigation = nil
		return
	}
	p.boot = false
	p.ticket = m.ticket()
}

func (m *operatorModel) applyPendingNavigation(ticket operatorTicket) tea.Cmd {
	p := m.pendingNavigation
	m.pendingNavigation = nil
	if p == nil {
		return nil
	}
	// Clamp is allowed to adjust a row on refresh, but never changes the intent's
	// selected identity. Before admission its original row was checked separately.
	if p.boot || p.ticket != ticket || p.ticket != m.ticket() || p.profile != m.connection || p.favorites != m.favoritesOnly || m.focus != 1 || m.navigationLevel() >= 3 || !m.pageSelectionCurrent() || m.pageSelectionExpired(time.Now()) {
		return nil
	}
	if p.service != "" {
		found := false
		for i, service := range m.overviewServices() {
			if service.ServiceID == p.service {
				m.row, m.scroll = i, i
				found = true
				break
			}
		}
		if !found {
			return nil
		}
	}
	for _, key := range p.keys {
		next, _ := m.Update(key)
		*m = next.(operatorModel)
	}
	if p.open && m.journey == "overview" && m.navigationLevel() == 1 {
		return m.openStackService("detail")
	}
	return nil
}
