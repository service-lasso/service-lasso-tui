package app

import (
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestCancellationRequiresConfirmationForTheOriginalOperation(t *testing.T) {
	m := dashboardTestModel()
	m.journey = "detail"
	m.ctx = t.Context()
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{
		OperationID: "original", CancellationSupported: true,
	}}
	press := func(key rune) tea.Cmd {
		next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{key}})
		m = next.(operatorModel)
		return cmd
	}
	if press('C') != nil || !strings.Contains(m.View(), "Cancel operation?") || m.cancelInFlight {
		t.Fatal("C must open confirmation without dispatching")
	}
	if press('r') != nil || m.cancelReviewID != "original" {
		t.Fatal("other actions must stay blocked while reviewing cancellation")
	}
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if cmd != nil || m.cancelReviewID != "" || m.cancelInFlight {
		t.Fatal("escape must dismiss without dispatching")
	}
	press('C')
	m.operation.Operation.OperationID = "another"
	if press('y') != nil || m.cancelInFlight {
		t.Fatal("confirmation must not transfer to another operation")
	}
	m.operation.Operation.CancellationSupported = false
	if press('C') != nil || m.cancelReviewID != "" {
		t.Fatal("Core must advertise cancellation before confirmation")
	}
	m.operation.Operation.CancellationSupported = true
	press('C')
	if press('y') == nil || !m.cancelInFlight || m.cancelReviewID != "" {
		t.Fatal("confirmation should start one original cancellation")
	}
}
