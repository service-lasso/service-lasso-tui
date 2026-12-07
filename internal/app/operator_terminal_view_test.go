package app

import (
	"context"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestOperatorTerminalReservedKeysAndBoundConfirmation(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.ctx = context.Background()
	m.binding = api.OperatorContext{
		InstanceBinding: "slrc_" + strings.Repeat("a", 64), WorkspaceBinding: "slrc_" + strings.Repeat("b", 64),
		ActorBinding: "slrc_" + strings.Repeat("c", 64), ClientBinding: "slrc_" + strings.Repeat("d", 64),
	}
	m.acceptPageSelection(m.ticket())
	if m.beginTerminalView() == nil || m.terminal == nil {
		t.Fatal("missing Service Details terminal entry")
	}
	state := m.terminal
	state.attached, state.inputAllowed, state.busy = true, true, 0
	if m.handleTerminalKey(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("e")}) != nil || state.attachment.inputQueued() {
		t.Fatal("key was queued while read-only")
	}
	if command := m.handleTerminalKey(tea.KeyMsg{Type: tea.KeyF2}); command == nil || state.busy != operatorTerminalPreview {
		t.Fatal("F2 did not request a preview")
	}
	state.previewUntil = time.Now().Add(time.Minute)
	state.busy = 0
	if strings.Contains(ansi.Strip(m.View()), "Input enabled") || !strings.Contains(ansi.Strip(m.View()), "Confirm terminal input") {
		t.Fatal("preview UI did not clearly request separate confirmation")
	}
	if command := m.handleTerminalKey(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("enter"), Paste: true}); command != nil {
		t.Fatal("paste committed an approval")
	}
	if command := m.handleTerminalKey(tea.KeyMsg{Type: tea.KeyEnter}); command == nil || state.busy != operatorTerminalEnable {
		t.Fatal("separate Enter did not dispatch confirmation")
	}
	stale := operatorTerminalEvent{id: state.id - 1, ticket: state.attachment.ticket, action: operatorTerminalEnable, inputEnabled: true}
	if m.acceptTerminalEvent(stale) != nil || state.inputEnabled {
		t.Fatal("another attachment enabled this controller")
	}
	state.busy, state.inputEnabled = 0, true
	key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("e")}
	if m.handleTerminalKey(key) == nil || !state.attachment.inputQueued() {
		t.Fatal("confirmed input was not queued")
	}
	next, cleanup := m.Update(tea.KeyMsg{Type: tea.KeyCtrlCloseBracket})
	result := next.(operatorModel)
	if cleanup == nil || result.terminal != nil || result.terminalCleanup == nil || state.attachment.inputQueued() || state.attachment.ctx.Err() == nil {
		t.Fatal("reserved local detach did not hide view and cancel input immediately")
	}
	next, _ = result.Update(cleanup())
	if next.(operatorModel).terminalCleanup != nil {
		t.Fatal("detached fixture left pending state")
	}
}

func TestOperatorTerminalInputIsFiniteAndNoHostShortcutIsEncoded(t *testing.T) {
	for _, key := range []tea.KeyMsg{
		{Type: tea.KeyCtrlCloseBracket}, {Type: tea.KeyCtrlC}, {Type: tea.KeyF2},
		{Type: tea.KeyRunes, Alt: true, Runes: []rune("a")},
		{Type: tea.KeyRunes, Paste: true, Runes: []rune("safe\x1b]52;c;ignored")},
		{Type: tea.KeyRunes, Paste: true, Runes: []rune(strings.Repeat("界", terminalPasteBytes))},
	} {
		if got := operatorTerminalKeyBytes(key); len(got) != 0 {
			t.Fatal("a reserved or unsafe key was encoded")
		}
	}
	if paste := operatorTerminalKeyBytes(tea.KeyMsg{Type: tea.KeyRunes, Paste: true,
		Runes: []rune("é\r\n界\r\tend\n")}); string(paste) != "é\r界\r\tend\r" {
		t.Fatal("paste line breaks were not normalized")
	}
}
