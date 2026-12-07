package app

import (
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

const terminalPollDelay = 200 * time.Millisecond

type operatorTerminalViewState struct {
	attachment   *operatorTerminalAttachment
	id           uint64
	busy         operatorTerminalAction
	pending      operatorTerminalAction
	attached     bool
	inputAllowed bool
	inputEnabled bool
	closed       bool
	catchingUp   bool
	pollDue      bool
	pollPending  bool
	resizeDue    bool
	previewUntil time.Time
	warning      string
	failed       bool
}

type operatorTerminalPoll struct{ id uint64 }
type operatorTerminalDetached struct {
	id      uint64
	warning string
}

func (m *operatorModel) beginTerminalView() tea.Cmd {
	if m.journey != "detail" || m.focus != 1 || m.detail == nil || m.detail.Summary.ServiceID != m.service ||
		!m.pageSelectionCurrent() || m.formReadFailed() || m.loading || !m.binding.Valid() ||
		m.draft.Dirty || m.draft.Sent || m.draft.Retired {
		return nil
	}
	if m.terminalCleanup != nil {
		m.warning = "Wait for the previous terminal attachment to close."
		return nil
	}
	m.terminalSerial++
	attachment := newOperatorTerminalAttachment(m.ctx, m.client, m.ticket())
	m.terminal = &operatorTerminalViewState{attachment: attachment, id: m.terminalSerial}
	m.terminalResize()
	return m.terminalDispatch(operatorTerminalAttach)
}

func (m *operatorModel) terminalDispatch(action operatorTerminalAction) tea.Cmd {
	state := m.terminal
	state.busy = action
	attachment, id := state.attachment, state.id
	return func() tea.Msg {
		result := attachment.run(action)
		result.id = id
		return result
	}
}

func (m *operatorModel) terminalResize() tea.Cmd {
	state := m.terminal
	rows, cols := operatorTerminalViewport(m.width, m.height)
	state.attachment.resizeTo(api.TerminalSize{Rows: rows, Cols: cols})
	state.resizeDue = state.inputEnabled
	return m.terminalNext()
}

func operatorTerminalViewport(width, height int) (rows, cols int) {
	return max(1, min(terminalScreenRows, height-6)), max(1, min(terminalScreenCols, width-2))
}

func (m *operatorModel) terminalNext() tea.Cmd {
	state := m.terminal
	if state.busy != 0 || !state.attached || state.failed {
		return nil
	}
	if state.pending != 0 {
		action := state.pending
		state.pending = 0
		return m.terminalDispatch(action)
	}
	if state.inputEnabled && state.resizeDue {
		state.resizeDue = false
		return m.terminalDispatch(operatorTerminalResize)
	}
	if state.inputEnabled && state.attachment.inputQueued() {
		return m.terminalDispatch(operatorTerminalInput)
	}
	if state.closed && !state.catchingUp {
		return nil
	}
	if state.pollDue {
		state.pollDue = false
		return m.terminalDispatch(operatorTerminalRead)
	}
	if !state.pollPending {
		state.pollPending = true
		id := state.id
		return tea.Tick(terminalPollDelay, func(time.Time) tea.Msg { return operatorTerminalPoll{id: id} })
	}
	return nil
}

func (m *operatorModel) acceptTerminalEvent(event operatorTerminalEvent) tea.Cmd {
	state := m.terminal
	if state == nil || state.id != event.id || !m.current(event.ticket) || event.action != state.busy {
		return nil
	}
	state.busy = 0
	if state.pending != operatorTerminalDisable {
		state.inputEnabled = event.inputEnabled
	}
	switch event.action {
	case operatorTerminalAttach:
		state.attached = event.message == ""
		state.inputAllowed = event.inputAllowed
		state.failed = !state.attached
		state.pollDue = state.attached
	case operatorTerminalRead:
		state.failed = event.message != ""
		if event.closed || state.failed {
			state.previewUntil = time.Time{}
			state.inputEnabled = false
			state.attachment.discardInput()
		}
		state.closed = event.closed
		state.catchingUp = event.catchingUp
		state.pollDue = event.closed && event.catchingUp
	case operatorTerminalPreview:
		if state.pending != operatorTerminalDisable {
			state.previewUntil = event.previewExpiresAt
		}
	case operatorTerminalEnable:
		state.resizeDue = state.inputEnabled
	}
	if event.message != "" || event.action != operatorTerminalRead {
		state.warning = event.message
	}
	if state.failed && state.attached {
		// Close any control authority while the visible failure remains.
		attachment := state.attachment
		attachment.retire()
		return func() tea.Msg {
			_ = attachment.detach()
			return nil
		}
	}
	return m.terminalNext()
}

func (m *operatorModel) handleTerminalKey(key tea.KeyMsg) tea.Cmd {
	state := m.terminal
	if !key.Paste && !key.Alt {
		switch key.Type {
		case tea.KeyCtrlCloseBracket:
			m.terminal = nil
			return nil
		case tea.KeyCtrlC:
			m.invalidate()
			return tea.Quit
		case tea.KeyEscape:
			if !state.previewUntil.IsZero() {
				state.cancelApproval()
				return m.terminalNext()
			}
			if !state.inputEnabled {
				m.terminal = nil
				return nil
			}
		case tea.KeyF2:
			if state.inputEnabled || !state.previewUntil.IsZero() || state.busy == operatorTerminalPreview ||
				state.busy == operatorTerminalEnable || state.pending == operatorTerminalEnable {
				state.cancelApproval()
			} else if state.inputAllowed && !state.closed && !state.failed && state.pending == 0 && state.busy != operatorTerminalDisable {
				state.pending = operatorTerminalPreview
				state.warning = ""
			}
			return m.terminalNext()
		case tea.KeyEnter:
			if !state.previewUntil.IsZero() {
				expires := state.previewUntil
				state.previewUntil = time.Time{}
				if !time.Now().Before(expires) {
					state.warning = "The input confirmation expired. Request a new confirmation."
				} else if m.width < 50 || m.height < 7 {
					state.previewUntil = expires
					state.warning = "Enlarge the terminal to review input access."
				} else {
					state.pending = operatorTerminalEnable
				}
				return m.terminalNext()
			}
		}
	}
	if !state.inputEnabled || state.closed {
		return nil
	}
	data := operatorTerminalKeyBytes(key)
	defer clear(data)
	if len(data) == 0 {
		return nil
	}
	if !state.attachment.queueInput(data) {
		state.warning = "Terminal input is busy. Wait before typing again."
		return nil
	}
	return m.terminalNext()
}

func (s *operatorTerminalViewState) cancelApproval() {
	s.inputEnabled = false
	s.previewUntil = time.Time{}
	s.pending = operatorTerminalDisable
	s.attachment.discardInput()
}

func (m operatorModel) terminalView() string {
	state := m.terminal
	width, height := m.width, m.height
	if width < 1 || height < 1 {
		return ""
	}
	lines := []string{
		operatorRender(operatorBandStyle.Bold(true).Foreground(operatorTeal), padLine(" Service Lasso · Terminal", width)),
		" " + operatorText(state.attachment.ticket.Service),
	}
	mode, keys := "Read-only", "Ctrl+] Detach"
	switch {
	case state.failed:
		mode = "Unavailable"
	case state.closed && state.catchingUp:
		mode = "Closed · reading final output"
	case state.closed:
		mode = "Closed · final output"
	case !state.attached:
		mode = "Opening read-only attachment…"
	case state.inputEnabled:
		mode = "Input enabled"
		keys = "F2 Read-only · " + keys
	case !state.previewUntil.IsZero():
		mode = "Confirm terminal input and process resize"
		keys = "Enter Enable · Esc Cancel · " + keys
	case state.inputAllowed:
		keys = "F2 Request input · " + keys
	}
	lines = append(lines, " "+mode, " "+keys)
	rows, cols := operatorTerminalViewport(width, height)
	cells, gap := state.attachment.rendered(cols, rows)
	if state.warning != "" {
		lines = append(lines, " "+state.warning)
	} else if gap {
		lines = append(lines, " Some earlier output was discarded by Core.")
	} else {
		lines = append(lines, "")
	}
	lines = append(lines, cells...)
	if len(lines) > height {
		lines = lines[:height]
	}
	for index := range lines {
		lines[index] = padLine(lines[index], width)
	}
	return strings.Join(lines, "\n")
}

// Program shutdown also happens on transport errors and external signals that
// never become a key in the model.
func closeOperatorTerminalModel(model tea.Model) {
	switch model := model.(type) {
	case connectionModel:
		closeOperatorTerminalModel(model.child)
	case operatorModel:
		if model.terminal != nil {
			_ = model.terminal.attachment.detach()
		}
		if model.terminalCleanup != nil {
			_ = model.terminalCleanup.attachment.detach()
		}
	}
}

func operatorTerminalViewActive(model tea.Model) bool {
	switch model := model.(type) {
	case connectionModel:
		return operatorTerminalViewActive(model.child)
	case operatorModel:
		return model.terminal != nil
	default:
		return false
	}
}
