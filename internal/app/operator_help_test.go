package app

import (
	tea "github.com/charmbracelet/bubbletea"
	"strings"
	"testing"
)

func TestOperatorHelpPreservesCurrentJourneyAndBlocksActions(t *testing.T) {
	for _, journey := range operatorViews {
		t.Run(journey, func(t *testing.T) {
			m := dashboardTestModel()
			m.journey, m.row, m.scroll = journey, 1, 1
			updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'?'}})
			opened := updated.(operatorModel)
			if cmd != nil || !opened.helpOpen {
				t.Fatal("help did not open read-only")
			}
			for _, want := range []string{"Keyboard help", "View: " + journey, "Esc / ?"} {
				if !strings.Contains(opened.View(), want) {
					t.Fatalf("help missing %q", want)
				}
			}
			for _, key := range []string{"y", "a", "r", "e", "c", "x"} {
				next, cmd := opened.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)})
				opened = next.(operatorModel)
				if cmd != nil || !opened.helpOpen || opened.journey != journey || opened.row != 1 || opened.scroll != 1 || opened.draft.Dirty {
					t.Fatalf("help dispatched or changed selection for %q", key)
				}
			}
			closed, cmd := opened.Update(tea.KeyMsg{Type: tea.KeyEsc})
			result := closed.(operatorModel)
			if cmd != nil || result.helpOpen || result.journey != journey || result.row != 1 || result.scroll != 1 {
				t.Fatal("Esc did not restore view")
			}
		})
	}
}

func TestOperatorHelpShowsContextAndPreservesLiteralInput(t *testing.T) {
	m := dashboardTestModel()
	m.helpOpen = true
	for _, check := range []struct{ journey, want string }{{"overview", "Pause/resume"}, {"detail", "sections"}, {"logs", "sections"}} {
		m.journey = check.journey
		if !strings.Contains(m.View(), check.want) {
			t.Fatalf("missing context %q", check.want)
		}
	}
	m.helpOpen = false
	m.journey = "logs"
	m.logSearchDraft = &operatorDraft{Text: "literal"}
	updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'?'}, Paste: true})
	result := updated.(operatorModel)
	if result.helpOpen || !strings.Contains(result.logSearchDraft.Text, "?") {
		t.Fatal("help consumed literal search input")
	}
}

func TestDashboardSidebarHasNoPlaceholderDestinations(t *testing.T) {
	m := dashboardTestModel()
	sidebar := strings.Join(m.dashboardSidebar(30, 30), "\n")
	for _, removed := range []string{"Security", "Settings", "Help Center", "Runtime", "Installed", "Network"} {
		if strings.Contains(sidebar, removed) {
			t.Fatalf("placeholder %q remains", removed)
		}
	}
	for _, real := range []string{"Service details", "Endpoints", "Metadata"} {
		if !strings.Contains(sidebar, real) {
			t.Fatalf("real destination %q missing", real)
		}
	}
}

func TestOperatorHelpOnlyAdvertisesCurrentViewBindings(t *testing.T) {
	for _, journey := range operatorViews {
		m := dashboardTestModel()
		m.journey, m.helpOpen = journey, true
		view := m.View()
		if !strings.Contains(view, m.navigationBreadcrumb()) || !strings.Contains(view, "Ctrl+K") {
			t.Fatalf("%s help lost scoped context/globals", journey)
		}
		for _, retired := range []string{"1/2/3", "A/Z", "Switch focus", "g  Return"} {
			if strings.Contains(view, retired) {
				t.Fatalf("%s advertises retired %s", journey, retired)
			}
		}
		if strings.Contains(view, "f Cycle filter") != (len(operatorFilterValues(journey)) > 1) {
			t.Errorf("%s filter mismatch", journey)
		}
		if strings.Contains(view, "n Next page") != operatorPagedJourney(journey) {
			t.Errorf("%s pagination mismatch", journey)
		}
	}
}
