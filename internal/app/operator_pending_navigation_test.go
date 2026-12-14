package app

import (
	"context"
	"errors"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func navigationPage258(ids ...string) api.OperatorPage[api.OperatorService] {
	rows := make([]api.OperatorService, 0, len(ids))
	for _, id := range ids {
		rows = append(rows, operatorJourneyService(id))
	}
	return api.OperatorPage[api.OperatorService]{SnapshotID: "snapshot-258", SourceRevision: "revision", ExpiresAt: "2099-10-08T00:00:00.000Z", Rows: rows}
}
func navigationInitial258() operatorModel {
	return operatorModel{ctx: context.Background(), epoch: 1, journey: "overview", focus: 1, loading: true, height: 24}
}
func navigationLoad258(m operatorModel, page api.OperatorPage[api.OperatorService]) operatorModel {
	next, _ := m.Update(operatorLoaded{Ticket: m.ticket(), Data: page})
	return next.(operatorModel)
}
func TestPendingNavigation258FirstReadAndReturn(t *testing.T) {
	m := navigationInitial258()
	for _, key := range []tea.KeyType{tea.KeyDown, tea.KeyDown, tea.KeyEnter, tea.KeyEnter, tea.KeyDown} {
		m = navigationKey243(m, tea.KeyMsg{Type: key})
	}
	m = navigationLoad258(m, navigationPage258("first", "second", "third", "fourth"))
	if m.service != "third" || m.navigationLevel() != 2 || m.pendingNavigation != nil {
		t.Fatalf("startup gesture failed: service %q row %d", m.service, m.row)
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.journey != "overview" || m.row != 2 || m.navigationLevel() != 1 {
		t.Fatal("Escape did not restore third row")
	}
}
func TestPendingNavigation258BootstrapBinding(t *testing.T) {
	for _, changed := range []string{"none", "epoch", "profile", "replacement", "failure", "route", "filter", "context"} {
		t.Run(changed, func(t *testing.T) {
			m := navigationInitial258()
			m.loading = false
			m.bootInFlight = true
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyDown})
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
			profile := m.connection
			switch changed {
			case "epoch":
				m.epoch++
			case "profile":
				m.connection = "other"
			case "replacement":
				m.request++
			case "route":
				m.journey = "fleet"
			case "filter":
				m.favoritesOnly = true
			case "context":
				m.binding = selectedOperatorTestContext("b")
			case "failure":
				next, _ := m.Update(operatorBooted{Epoch: m.epoch, Err: errors.New("unavailable")})
				m = next.(operatorModel)
				if m.pendingNavigation != nil {
					t.Fatal("failed bootstrap retained navigation")
				}
				return
			}
			before := m.ticket()
			// Exact admission transfer, including the new authenticated binding.
			m.bootInFlight = false
			m.loading = true
			m.request++
			m.binding = selectedOperatorTestContext("authenticated")
			m.bindBootstrapNavigation(before, profile)
			m = navigationLoad258(m, navigationPage258("first", "second"))
			if changed == "none" {
				if m.service != "second" {
					t.Fatal("same bootstrap lost input")
				}
			} else if m.service != "" {
				t.Fatal("foreign bootstrap acquired intent")
			}
		})
	}
}
func TestPendingNavigation258RefreshIdentity(t *testing.T) {
	for _, missing := range []bool{false, true} {
		t.Run(map[bool]string{false: "moved", true: "missing"}[missing], func(t *testing.T) {
			m := navigationInitial258()
			m.loading = false
			m = navigationLoad258(m, navigationPage258("first", "selected", "third"))
			m.row = 1
			m.scroll = 1
			m.loading = true
			m.request++
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
			ids := []string{"selected", "first", "third"}
			if missing {
				ids = []string{"first", "third"}
			}
			m = navigationLoad258(m, navigationPage258(ids...))
			if missing {
				if m.service != "" {
					t.Fatal("deleted selected identity opened successor")
				}
			} else if m.service != "selected" || m.navigationParent.Row != 0 {
				t.Fatal("moved identity was not resolved")
			}
		})
	}
}
func TestPendingNavigation258Retirement(t *testing.T) {
	for _, change := range []string{"epoch", "profile", "context", "filter", "selection", "row", "scroll", "request", "view", "failure", "bad-page"} {
		t.Run(change, func(t *testing.T) {
			m := navigationInitial258()
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyDown})
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
			old := m.ticket()
			switch change {
			case "epoch":
				m.epoch++
			case "profile":
				m.connection = "other"
			case "context":
				m.binding = selectedOperatorTestContext("b")
			case "filter":
				m.favoritesOnly = true
			case "selection":
				m.selection++
			case "row":
				m.row++
			case "scroll":
				m.scroll++
			case "request":
				m.request++
			case "view":
				m.journey = "fleet"
			}
			if old != m.ticket() {
				stale, _ := m.Update(operatorLoaded{Ticket: old, Data: navigationPage258("first", "second")})
				m = stale.(operatorModel)
			}
			msg := operatorLoaded{Ticket: m.ticket(), Data: navigationPage258("first", "second")}
			if change == "failure" {
				msg.Err = errors.New("read failed")
			}
			if change == "bad-page" {
				msg.Data = api.OperatorPage[api.OperatorService]{}
			}
			next, _ := m.Update(msg)
			m = next.(operatorModel)
			if m.service != "" || m.pendingNavigation != nil {
				t.Fatal("retired intent survived", change)
			}
		})
	}
}
func TestPendingNavigation258MovementAndNoTaskReplay(t *testing.T) {
	m := navigationInitial258()
	m.loading = false
	m = navigationLoad258(m, navigationPage258("first", "second", "third"))
	m.loading = true
	m.request++
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyDown})
	if m.row != 1 || m.pendingNavigation != nil {
		t.Fatal("safe admitted movement was deferred")
	}
	for _, journey := range []string{"lifecycle", "config", "removal", "fleet"} {
		m := navigationInitial258()
		m.journey = journey
		if journey != "fleet" {
			m.service = "first"
		}
		if m.deferNavigationKey(tea.KeyMsg{Type: tea.KeyEnter}) {
			t.Fatal("task Enter deferred", journey)
		}
	}
	m = navigationInitial258()
	for i := 0; i < operatorPendingNavigationLimit+10; i++ {
		m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyDown})
	}
	if len(m.pendingNavigation.keys) != operatorPendingNavigationLimit {
		t.Fatal("unbounded input")
	}
	m = navigationRune243(m, "F")
	if m.pendingNavigation != nil {
		t.Fatal("filter gesture did not retire intent")
	}
}
