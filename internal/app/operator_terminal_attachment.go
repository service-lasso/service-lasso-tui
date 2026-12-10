package app

import (
	"context"
	"errors"
	"sync"
	"time"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type operatorTerminalAction uint8

const (
	operatorTerminalAttach operatorTerminalAction = iota + 1
	operatorTerminalRead
	operatorTerminalPreview
	operatorTerminalEnable
	operatorTerminalDisable
	operatorTerminalInput
	operatorTerminalResize
)

// operatorTerminalEvent is the entire completion visible to the message
// lifecycle. It contains no attachment, frame, lease, input or approval.
type operatorTerminalEvent struct {
	id               uint64
	ticket           operatorTicket
	action           operatorTerminalAction
	inputAllowed     bool
	inputEnabled     bool
	closed           bool
	catchingUp       bool
	previewExpiresAt time.Time
	message          string
}

type operatorTerminalAttachment struct {
	ticket operatorTicket
	client *api.Client
	ctx    context.Context
	cancel context.CancelFunc

	// Network operations are serial. Closing the local view does not acquire
	// this lock, so it can immediately cancel an in-flight operation.
	network sync.Mutex
	viewer  *api.TerminalViewer
	cursor  int64

	mu      sync.Mutex
	retired bool
	screen  *terminalScreen
	gap     bool
	size    api.TerminalSize
	input   []byte
}

func newOperatorTerminalAttachment(ctx context.Context, client *api.Client, ticket operatorTicket) *operatorTerminalAttachment {
	ctx, cancel := context.WithCancel(ctx)
	return &operatorTerminalAttachment{ticket: ticket, client: client, ctx: ctx, cancel: cancel}
}

func (a *operatorTerminalAttachment) queueInput(data []byte) bool {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.retired || len(data) == 0 || len(data) > terminalQueueBytes-len(a.input) {
		return false
	}
	if a.input == nil {
		a.input = make([]byte, 0, terminalQueueBytes)
	}
	a.input = append(a.input, data...)
	return true
}

func (a *operatorTerminalAttachment) inputQueued() bool {
	a.mu.Lock()
	defer a.mu.Unlock()
	return len(a.input) > 0
}

func (a *operatorTerminalAttachment) discardInput() {
	a.mu.Lock()
	defer a.mu.Unlock()
	clear(a.input)
	a.input = nil
}

func (a *operatorTerminalAttachment) takeInput() []byte {
	a.mu.Lock()
	defer a.mu.Unlock()
	data := a.input
	a.input = nil
	return data
}

func (a *operatorTerminalAttachment) resizeTo(size api.TerminalSize) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.size = size
}

func (a *operatorTerminalAttachment) wantedSize() api.TerminalSize {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.size
}

func (a *operatorTerminalAttachment) rendered(width, height int) (lines []string, gap bool) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.screen != nil {
		lines = a.screen.render(width, height)
	}
	return lines, a.gap
}

func (a *operatorTerminalAttachment) retire() {
	a.cancel()
	a.mu.Lock()
	defer a.mu.Unlock()
	a.retired = true
	if a.screen != nil {
		a.screen.reset()
		a.screen = nil
	}
	clear(a.input)
	a.input = nil
}

func (a *operatorTerminalAttachment) detach() string {
	a.retire()
	a.network.Lock()
	defer a.network.Unlock()
	if a.viewer == nil {
		return ""
	}
	defer func() { a.viewer = nil }()
	ctx, cancel := context.WithTimeout(context.WithoutCancel(a.ctx), 2*time.Second)
	defer cancel()
	err := a.viewer.Detach(ctx)
	var refusal *api.OperatorPublicError
	if errors.As(err, &refusal) && refusal.Code == "binding_stale" {
		return "" // The runtime already retired this viewer.
	}
	if err != nil {
		return "Core did not confirm detach. The local terminal closed."
	}
	return ""
}

func (a *operatorTerminalAttachment) attach(event *operatorTerminalEvent) error {
	if err := operatorSameContext(a.ctx, a.client, a.ticket.Binding); err != nil {
		return err
	}
	metadata, err := a.client.OperatorTerminalMetadata(a.ctx, a.ticket.Service)
	if err != nil {
		return err
	}
	if !metadata.Availability.Available {
		return &api.OperatorPublicError{Code: *metadata.Availability.ReasonCode}
	}
	viewer, size, err := a.client.OperatorTerminalAttach(a.ctx, metadata)
	if err != nil {
		return err
	}
	a.viewer = viewer
	event.inputAllowed = metadata.InputAllowed
	a.mu.Lock()
	defer a.mu.Unlock()
	if !a.retired {
		a.screen = newTerminalScreen(size.Rows, size.Cols)
	}
	return nil
}

func (a *operatorTerminalAttachment) read(event *operatorTerminalEvent) error {
	output, err := a.viewer.ReadOutput(a.ctx, a.cursor, func(gap bool, data []byte) {
		a.mu.Lock()
		defer a.mu.Unlock()
		if a.screen == nil {
			return
		}
		if gap {
			a.screen.reset()
			a.gap = true
		}
		a.screen.feed(data)
	})
	if err != nil {
		return err
	}
	a.cursor = output.Sequence
	event.catchingUp = output.Sequence < output.LatestSequence
	event.closed = output.Closed
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.screen != nil {
		a.screen.resize(output.Size.Rows, output.Size.Cols)
	}
	return nil
}

func (a *operatorTerminalAttachment) run(action operatorTerminalAction) operatorTerminalEvent {
	a.network.Lock()
	defer a.network.Unlock()
	event := operatorTerminalEvent{ticket: a.ticket, action: action}
	if a.ctx.Err() != nil {
		return event
	}
	if action != operatorTerminalAttach && a.viewer == nil {
		event.message = "Open a terminal attachment first."
		return event
	}
	var err error
	switch action {
	case operatorTerminalAttach:
		err = a.attach(&event)
	case operatorTerminalRead:
		err = a.read(&event)
	case operatorTerminalPreview:
		event.previewExpiresAt, err = a.viewer.PreviewInput(a.ctx)
	case operatorTerminalEnable:
		err = a.viewer.EnableInput(a.ctx)
	case operatorTerminalDisable:
		a.discardInput()
		err = a.viewer.DisableInput(a.ctx)
	case operatorTerminalInput:
		data := a.takeInput()
		defer clear(data)
		if len(data) > 0 {
			err = a.viewer.Input(a.ctx, data)
		}
	case operatorTerminalResize:
		size := a.wantedSize()
		err = a.viewer.Resize(a.ctx, size)
		if err == nil {
			a.mu.Lock()
			if a.screen != nil {
				a.screen.resize(size.Rows, size.Cols)
			}
			a.mu.Unlock()
		}
	}
	if err != nil && (action == operatorTerminalEnable || action == operatorTerminalInput || action == operatorTerminalResize) {
		// A refused or ambiguous input never authorizes a retry. Close the
		// local control path and ask Core to release its reservation.
		a.discardInput()
		_ = a.viewer.DisableInput(a.ctx)
	}
	event.inputEnabled = a.viewer != nil && a.viewer.InputEnabled()
	event.message = operatorTerminalMessage(err)
	return event
}

func operatorTerminalMessage(err error) string {
	var refusal *api.OperatorPublicError
	if errors.As(err, &refusal) {
		switch refusal.Code {
		case "binding_stale":
			return "Terminal attachment expired or changed. Reopen Terminal."
		case "dependency_blocked":
			return "The service terminal or requested input mode is unavailable."
		case "permission_denied":
			return "Terminal access denied. A local connection and permission are required."
		case "confirmation_required":
			return "The input confirmation expired. Request a new confirmation."
		case "unsupported_capability":
			return "This service does not expose a managed terminal."
		case "limit_exceeded":
			return "The terminal attachment limit was reached. Try again later."
		}
	}
	return api.SafeError(err)
}
