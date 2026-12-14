package app

import (
	"context"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func TestFocusedTaskPrintableHostKeys254(t *testing.T) {
	cases := []struct {
		name  string
		setup func(*operatorModel)
		text  func(operatorModel) string
	}{
		{"config", func(m *operatorModel) { m.draft = operatorDraft{Dirty: true, Action: "config_patch"} }, func(m operatorModel) string { return m.draft.Text }},
		{"queue timestamp", func(m *operatorModel) { m.draft = operatorDraft{Dirty: true, Action: "queue_defer"} }, func(m operatorModel) string { return m.draft.Text }},
		{"confirmation", func(m *operatorModel) { m.draft = operatorDraft{Dirty: true, Preview: &api.OperatorPreview{}} }, func(m operatorModel) string { return m.draft.Text }},
		{"log search", func(m *operatorModel) { m.logSearchDraft = &operatorDraft{} }, func(m operatorModel) string { return m.logSearchDraft.Text }},
		{"register", func(m *operatorModel) { m.registerForm = &operatorRegisterForm{Field: 1} }, func(m operatorModel) string { return m.registerForm.Tag }},
		{"register phrase", func(m *operatorModel) {
			m.registerForm = &operatorRegisterForm{Preview: &api.OperatorRegisterPreview{}}
		}, func(m operatorModel) string { return m.registerForm.Text }},
		{"catalog phrase", func(m *operatorModel) {
			m.catalogInstall = &operatorCatalogInstall{Preview: &api.OperatorCatalogPreview{}}
		}, func(m operatorModel) string { return m.catalogInstall.Text }},
		{"restore phrase", func(m *operatorModel) { m.configHistory.Restore = &operatorConfigRestore{} }, func(m operatorModel) string { return m.configHistory.Restore.Text }},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			m := operatorModel{journey: "config", width: 80, height: 24}
			tc.setup(&m)
			for _, r := range "q?:" {
				next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}})
				m = next.(operatorModel)
				if cmd != nil || m.helpOpen || m.palette != nil || m.discardQuitReview {
					t.Fatal("printable input escaped editor")
				}
			}
			if tc.text(m) != "q?:" {
				t.Fatalf("text = %q", tc.text(m))
			}
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyCtrlK})
			m = next.(operatorModel)
			if cmd != nil || m.palette != nil || tc.text(m) != "q?:" {
				t.Fatal("Ctrl+K escaped editor")
			}
			_, cmd = m.Update(tea.KeyMsg{Type: tea.KeyCtrlC})
			if cmd == nil {
				t.Fatal("Ctrl+C lost quit")
			}
			if _, ok := cmd().(tea.QuitMsg); !ok {
				t.Fatal("Ctrl+C not quit")
			}
		})
	}
}

func TestDirtyUnsentQuitReview254(t *testing.T) {
	m := operatorModel{journey: "config", width: 80, height: 24, draft: operatorDraft{Dirty: true, Text: "retained", SetupReview: true}}
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	review := next.(operatorModel)
	if cmd != nil || !review.discardQuitReview || !strings.Contains(review.View(), "Discard draft and quit? y/N") {
		t.Fatal("missing discard review")
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyRunes, Runes: []rune("n")}, {Type: tea.KeyEsc}, {Type: tea.KeyRunes, Runes: []rune("y"), Paste: true}, {Type: tea.KeyRunes, Runes: []rune("y"), Alt: true}} {
		next, cmd = review.Update(key)
		cancelled := next.(operatorModel)
		if cmd != nil || cancelled.discardQuitReview || cancelled.draft.Text != "retained" || !cancelled.draft.Dirty {
			t.Fatal("cancel altered draft or dispatched")
		}
	}
	_, cmd = review.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("y")})
	if cmd == nil {
		t.Fatal("confirmation did not quit")
	}
	if _, ok := cmd().(tea.QuitMsg); !ok {
		t.Fatal("confirmation dispatched mutation")
	}
	for _, sent := range []bool{false, true} {
		base := m
		base.draft.Sent = sent
		base.draft.Retired = !sent
		next, cmd = base.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
		actual := next.(operatorModel)
		if cmd == nil || actual.discardQuitReview || actual.draft.Text != "retained" {
			t.Fatal("retained custody changed")
		}
	}
}

func TestManagedTerminalOwnsKeysBeforeHost254(t *testing.T) {
	for _, enabled := range []bool{true} {
		m := serviceDetailsModel(80, 24)
		m.ctx = context.Background()
		m.binding = api.OperatorContext{InstanceBinding: "slrc_" + strings.Repeat("a", 64), WorkspaceBinding: "slrc_" + strings.Repeat("b", 64), ActorBinding: "slrc_" + strings.Repeat("c", 64), ClientBinding: "slrc_" + strings.Repeat("d", 64)}
		m.acceptPageSelection(m.ticket())
		if m.beginTerminalView() == nil {
			t.Fatal("terminal fixture missing")
		}
		state := m.terminal
		state.attached, state.inputAllowed, state.inputEnabled, state.busy = true, true, enabled, 0
		for _, r := range "q?:" {
			next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}})
			m = next.(operatorModel)
			if m.helpOpen || m.palette != nil || m.terminal == nil {
				t.Fatal("terminal key escaped to host")
			}
		}
		if state.attachment.inputQueued() != enabled {
			t.Fatal("terminal input authorization changed")
		}
		next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyCtrlCloseBracket})
		m = next.(operatorModel)
		if m.terminal != nil || cmd == nil {
			t.Fatal("reserved detach lost ownership")
		}
		m.Update(cmd())
	}
}

func TestConnectionFieldsOwnPrintableHostKeys254(t *testing.T) {
	for _, step := range []string{"target", "credential"} {
		m := connectionModel{step: step}
		for _, r := range "q?:" {
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}})
			if cmd != nil {
				t.Fatal("connection field dispatched")
			}
			m = next.(connectionModel)
		}
		if step == "target" && m.target != "q?:" || step == "credential" && m.credential != "q?:" {
			t.Fatal("connection text intercepted")
		}
	}
}

func terminalInputFixture254(t *testing.T) operatorModel {
	t.Helper()
	m := serviceDetailsModel(80, 24)
	m.ctx = context.Background()
	m.binding = api.OperatorContext{InstanceBinding: "slrc_" + strings.Repeat("a", 64), WorkspaceBinding: "slrc_" + strings.Repeat("b", 64), ActorBinding: "slrc_" + strings.Repeat("c", 64), ClientBinding: "slrc_" + strings.Repeat("d", 64)}
	m.acceptPageSelection(m.ticket())
	if m.beginTerminalView() == nil {
		t.Fatal("terminal fixture missing")
	}
	return m
}

func TestReadOnlyTerminalGlobals254(t *testing.T) {
	for _, key := range []tea.KeyMsg{{Type: tea.KeyRunes, Runes: []rune("?")}, {Type: tea.KeyRunes, Runes: []rune(":")}, {Type: tea.KeyCtrlK}} {
		m := terminalInputFixture254(t)
		next, _ := m.Update(key)
		actual := next.(operatorModel)
		if key.String() == "?" && !actual.helpOpen || key.String() != "?" && actual.palette == nil {
			t.Fatal("read-only terminal swallowed host global")
		}
		if actual.terminal.attachment.inputQueued() {
			t.Fatal("read-only global sent terminal input")
		}
		actual.terminal.attachment.cancel()
	}
	m := terminalInputFixture254(t)
	_, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("q")})
	if cmd == nil {
		t.Fatal("read-only q did not quit")
	}
	m.terminal.attachment.cancel()
}

func TestFocusedGlobalHintsAndArmedInterrupt254(t *testing.T) {
	m := operatorModel{journey: "config", service: "demo", width: 80, height: 24, draft: operatorDraft{Dirty: true, Action: "config_patch"}}
	for _, view := range []string{m.View(), m.operatorGlobalHints()} {
		if strings.Contains(view, "q Quit") || strings.Contains(view, "? Help") || strings.Contains(view, "Ctrl+K") {
			t.Fatal("focused field advertises suppressed global")
		}
	}
	armed := navigationKey243(m, tea.KeyMsg{Type: tea.KeyCtrlV})
	_, cmd := armed.Update(tea.KeyMsg{Type: tea.KeyCtrlC})
	if cmd == nil {
		t.Fatal("generic quote arm hid Ctrl+C")
	}
	if _, ok := cmd().(tea.QuitMsg); !ok {
		t.Fatal("generic armed interrupt did not quit")
	}
	m.discardQuitReview = true
	for _, size := range [][2]int{{80, 24}, {24, 5}, {12, 3}} {
		m.width, m.height = size[0], size[1]
		view := m.View()
		for _, line := range strings.Split(ansi.Strip(view), "\n") {
			if ansi.StringWidth(line) > m.width {
				t.Fatal("quit review overflow")
			}
		}
		if len(strings.Split(view, "\n")) > m.height {
			t.Fatal("quit review too tall")
		}
	}
	terminal := terminalInputFixture254(t)
	terminal.terminal.inputEnabled = true
	if strings.Contains(terminal.terminalView(), "q Quit") || strings.Contains(terminal.terminalView(), "Ctrl+V Quote") {
		t.Fatal("writable terminal advertises host quit")
	}
	terminal.helpOpen = true
	next, _ := terminal.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("?")})
	if next.(operatorModel).helpOpen || terminal.terminal.attachment.inputQueued() {
		t.Fatal("terminal bypassed Help overlay")
	}
	terminal.terminal.attachment.cancel()
}
