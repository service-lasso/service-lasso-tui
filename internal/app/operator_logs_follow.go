package app

import (
	"errors"
	"net/http"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const operatorLogsFollowInterval = time.Second
const operatorLogsRestartNotice = "Log output changed; restarted from the newest page."

// operatorFollowTick is an owned timer ticket. A stale sequence cannot start a
// read after follow was stopped or the connection/profile changed.
type operatorFollowTick struct{ Epoch, Sequence uint64 }

func (m *operatorModel) stopLogFollow() {
	m.logsNotice = ""
	if !m.followLogs {
		return
	}
	m.followLogs = false
	m.followTimer++
	m.followScheduled = false
}

func (m *operatorModel) nextLogFollowTick() tea.Cmd { return m.nextLogFollowTickAt(time.Now()) }
func (m *operatorModel) nextLogFollowTickAt(now time.Time) tea.Cmd {
	if !m.followLogs || m.followScheduled {
		return nil
	}
	m.followTimer++
	m.followScheduled = true
	epoch, sequence := m.epoch, m.followTimer
	delay := operatorLogsFollowInterval
	if p := m.observations[m.observationScope()]; p.Failures > 0 && p.Due.After(now) {
		delay = min(15*time.Second, p.Due.Sub(now))
	}
	return tea.Tick(delay, func(time.Time) tea.Msg {
		return operatorFollowTick{Epoch: epoch, Sequence: sequence}
	})
}

func (m *operatorModel) toggleLogFollow() tea.Cmd {
	if m.followLogs {
		m.stopLogFollow()
		return nil
	}
	m.followLogs = true
	m.followEpoch = m.epoch
	m.followService = m.service
	m.logsNotice = ""
	m.scrollLogsToNewest()
	return m.nextLogFollowTick()
}

// Core returns log rows oldest-first, including the newest window on page one.
// Keeping the last row selected shows the newest rows without reordering data.
func (m *operatorModel) scrollLogsToNewest() {
	if m.journey != "logs" || len(m.logViewerRows()) == 0 {
		m.row, m.scroll = 0, 0
		return
	}
	m.row = len(m.logViewerRows()) - 1
	visible := m.height - 12
	if visible < 1 {
		visible = 1
	}
	if m.row >= visible {
		m.scroll = m.row - visible + 1
	} else {
		m.scroll = 0
	}
}

func (m *operatorModel) followLogsCurrent() bool {
	return m.followLogs && m.journey == "logs" && m.service != "" &&
		m.epoch == m.followEpoch && m.service == m.followService
}

func (m *operatorModel) acceptFollowTick(msg operatorFollowTick) (operatorModel, tea.Cmd) {
	return m.acceptFollowTickAt(msg, time.Now())
}
func (m *operatorModel) acceptFollowTickAt(msg operatorFollowTick, now time.Time) (operatorModel, tea.Cmd) {
	if msg.Epoch != m.epoch || msg.Sequence != m.followTimer || !m.followLogs {
		return *m, nil
	}
	m.followScheduled = false
	if !m.followLogsCurrent() {
		m.stopLogFollow()
		return *m, nil
	}
	p := m.observations[m.observationScope()]
	if m.loading || m.observationOverlay() || m.navigationTask() || m.navigationTaskOpen || p.Failures > 0 && now.Before(p.Due) {
		return *m, m.nextLogFollowTickAt(now)
	}
	next := m.nextLogFollowTickAt(now)
	command := m.load(nil)
	if command != nil && m.loading {
		ticket := m.ticket()
		m.followReadTicket = &ticket
	}
	return *m, tea.Batch(command, next)
}

func operatorLogsRestartable(err error) bool {
	var public *api.OperatorPublicError
	if errors.As(err, &public) {
		return public.Code == "snapshot_expired" || public.Code == "source_replaced"
	}
	var transport *api.OperatorError
	if errors.As(err, &transport) {
		return transport.Status == http.StatusGone || transport.Status == http.StatusConflict
	}
	return false
}

// A stale cursor page is restarted once from the newest page. The replacement
// read uses a nil cursor, so a second failure cannot chain another restart.
func (m *operatorModel) restartLogsFromNewest(cursor *string) tea.Cmd {
	if m.journey != "logs" || cursor == nil {
		return nil
	}
	m.errorText = ""
	m.logsNotice = operatorLogsRestartNotice
	m.markPageStale()
	return m.load(nil)
}

func (m operatorModel) hiddenFollowResult(ticket operatorTicket) bool {
	return m.followReadTicket != nil && *m.followReadTicket == ticket && (m.observationOverlay() || m.navigationTask() || m.navigationTaskOpen)
}
