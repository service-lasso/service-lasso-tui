package app

import (
	"time"

	tea "github.com/charmbracelet/bubbletea"
)

// Pending input contains only presentation movement and a single read-only Stack
// open. It is never an event queue and cannot carry task or mutation input.
type operatorPendingNavigation struct {
	level       int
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
	return p != nil && p.level == m.navigationLevel() && p.ticket == m.ticket() && p.profile == m.connection && p.favorites == m.favoritesOnly && p.row == m.row && p.scroll == m.scroll && m.focus == 1 && m.navigationLevel() < 3 && !m.helpOpen && m.palette == nil
}

func (m *operatorModel) deferNavigationKey(key tea.KeyMsg) bool {
	if m.pendingNavigation != nil && !m.pendingNavigationScope(m.pendingNavigation) {
		m.pendingNavigation = nil
	}
	if m.navigationLevel() == 2 && m.navigationItem != "" {
		return false
	}
	if (!m.loading && !m.bootInFlight) || m.focus != 1 || m.navigationLevel() >= 3 || key.Paste || key.Alt {
		return false
	}
	movement := operatorMovementKey(key)
	if key.String() == "k" && m.navigationLevel() == 2 && m.service != "" {
		movement = false
	}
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
	if m.pendingNavigation == nil {
		m.pendingNavigation = &operatorPendingNavigation{level: m.navigationLevel(), ticket: m.ticket(), profile: m.connection, boot: m.bootInFlight, favorites: m.favoritesOnly, row: m.row, scroll: m.scroll}
	}
	p := m.pendingNavigation
	if open {
		p.open = true
		if len(p.keys) == 0 && m.pageSelectionCurrent() {
			services := m.overviewServices()
			if m.row >= 0 && m.row < len(services) {
				p.service = services[m.row].ServiceID
			} else {
				m.pendingNavigation = nil
				m.warning = "The selected service is unavailable; wait for the current Stack read."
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
	if p.level != m.navigationLevel() || m.navigationLevel() == 2 && m.navigationItem != "" || p.boot || p.ticket != ticket || p.ticket != m.ticket() || p.profile != m.connection || p.favorites != m.favoritesOnly || m.focus != 1 || m.navigationLevel() >= 3 || !m.pageSelectionCurrent() || m.pageSelectionExpired(time.Now()) {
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
			m.warning = "The selected service is no longer in the current Stack read."
			return nil
		}
	}
	for _, key := range p.keys {
		m.moveNavigationRow(key.String())
	}
	if p.open && m.journey == "overview" && m.navigationLevel() == 1 {
		return m.openStackService("detail")
	}
	return nil
}

// moveNavigationRow owns presentation-only row arithmetic for live and deferred input.
func (m *operatorModel) moveNavigationRow(key string) {
	if m.adminDetailActive() {
		m.moveAdminDetail(key)
		return
	}
	switch key {
	case "up", "k":
		if m.row > 0 {
			m.row--
		}
		if m.row < m.scroll {
			m.scroll = m.row
		}
	case "down", "j":
		if m.row+1 < m.rowCount() {
			m.row++
		}
		visible := m.height - 8
		if visible < 1 {
			visible = 1
		}
		if m.row >= m.scroll+visible {
			m.scroll = m.row - visible + 1
		}
	case "pgup":
		distance := m.height - 8
		if distance < 1 {
			distance = 1
		}
		m.scroll -= distance
		if m.scroll < 0 {
			m.scroll = 0
		}
		m.row = m.scroll
	case "pgdown":
		distance := m.height - 8
		if distance < 1 {
			distance = 1
		}
		m.scroll += distance
		if m.scroll >= m.rowCount() {
			m.scroll = m.rowCount() - 1
		}
		if m.scroll < 0 {
			m.scroll = 0
		}
		m.row = m.scroll
	case "home":
		m.row = 0
		m.scroll = 0
	case "end":
		m.row = m.rowCount() - 1
		if m.row < 0 {
			m.row = 0
		}
		m.scroll = m.row

	}
}
