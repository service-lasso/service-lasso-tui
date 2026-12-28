package app

import (
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
)

func TestLogs351HelpDuringFollowReadSettlesWithoutAnotherRead(t *testing.T) {
	m := logsFollowTestModel()
	m.initializeLogFollow()
	updated, _ := m.Update(operatorFollowTick{Epoch: m.epoch, Sequence: m.followTimer})
	m = updated.(operatorModel)
	if !m.loading || m.followReadTicket == nil {
		t.Fatal("controlled overlap did not start follow")
	}
	ticket, request := m.ticket(), m.request
	m = logsFollowKey(m, '?')
	if !m.helpOpen || strings.Contains(m.navigationFooter(), "Enter focus viewer") {
		t.Fatal("loading Help advertised an enabled viewer")
	}
	updated, _ = m.Update(operatorLoaded{Ticket: ticket})
	m = updated.(operatorModel)
	if m.loading || !m.helpOpen || m.request != request || !strings.Contains(m.navigationFooter(), "Enter focus viewer") {
		t.Fatal("hidden pending follow did not settle into enabled Help without another read")
	}
	m = logsFollowKey(m, '?')
	m = logViewerUpdate(m, tea.KeyMsg{Type: tea.KeyEnter})
	if !m.logViewer.Active || m.request != request {
		t.Fatal("one Enter after Help did not focus the admitted page")
	}
}

func TestLogs351UnavailableHelpCannotAdvertiseViewerAction(t *testing.T) {
	m := logsFollowTestModel()
	m.observations = make(map[observationScope]observationPoll)
	p := m.observations[m.observationScope()]
	p.Failures, p.RetentionAllowed = 1, false
	m.observations[m.observationScope()] = p
	m = logsFollowKey(m, '?')
	if !m.helpOpen || strings.Contains(strings.Join(m.operatorHelpLines(), "\n"), "Enter focus viewer") {
		t.Fatal("failed read Help advertised the viewer action")
	}
}
