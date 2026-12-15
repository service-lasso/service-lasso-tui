package app

import (
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestObservationNormalViewRetainsSafeConfigRowWithoutEditAdmission(t *testing.T) {
	withForcedColor(t, true)
	t.Setenv("NO_COLOR", "")
	m := sharedScreenFixture("config", "success", 120, 36)
	now := m.observationTime()
	m.acceptPageSelection(m.ticket())
	scope := m.observationScope()
	p := observationPoll{Observed: now.Add(-12 * time.Second), Displayed: now.Add(-12 * time.Second), RetentionAllowed: true}
	serial, _ := p.begin(now, 2*time.Second, true, false)
	m.setObservation(scope, p)
	m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Err: &api.OperatorError{Stage: "transport"}}}, now)
	view := m.View()
	plain := ansi.Strip(view)
	if !strings.Contains(plain, "PORT") || !strings.Contains(plain, "18080") || !strings.Contains(plain, "stale 12s") {
		t.Fatalf("normal View hid scoped last-good row: %s", plain)
	}
	muted := operatorUITheme().Paint("  retained", operatorUITheme().Muted, operatorUITheme().Bg)
	color := muted[:strings.Index(muted, "  retained")]
	var row string
	for _, line := range strings.Split(view, "\n") {
		if strings.Contains(ansi.Strip(line), "18080") {
			row = line
			break
		}
	}
	if color == "" || !strings.Contains(row, color) {
		t.Fatalf("normal View did not paint retained row muted: prefix=%q row=%q retained=%v level=%d", color, row, m.observationRetained(now), m.navigationLevel())
	}
	updated, command := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if command != nil || m.draft.Dirty || !m.formReadFailed() {
		t.Fatal("stale rendering granted edit admission")
	}
}
func TestObservationNormalViewWithholdsRevokedConfigRows(t *testing.T) {
	for _, err := range []error{&api.OperatorError{Stage: "context"}, &api.OperatorPublicError{Code: "permission_denied"}} {
		m := sharedScreenFixture("config", "success", 120, 36)
		m.acceptPageSelection(m.ticket())
		now := m.observationTime()
		scope := m.observationScope()
		p := observationPoll{Observed: now.Add(-time.Minute), RetentionAllowed: true}
		serial, _ := p.begin(now, 2*time.Second, true, false)
		m.setObservation(scope, p)
		m.acceptObservation(operatorObserved{Scope: scope, Ticket: m.ticket(), Serial: serial, Loaded: operatorLoaded{Ticket: m.ticket(), Err: err}}, now)
		view := ansi.Strip(m.View())
		if strings.Contains(view, "18080") {
			t.Fatal("revoked read rendered its retained values")
		}
		updated, command := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
		if command != nil || updated.(operatorModel).draft.Dirty {
			t.Fatal("revoked view enabled edit")
		}
	}
}
