package app

import (
	"context"
	"errors"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
	"net"
	"net/url"
	"strings"
	"time"
)

type onboardingRead struct {
	Status api.OnboardingStatus
	Err    error
}
type onboardingTick struct{}
type browserOnboardingModel struct {
	child                              tea.Model
	ctx                                context.Context
	target, origin                     string
	width, height                      int
	checking, pending, started, failed bool
}

func ValidateServiceAdminOrigin(value string) error {
	if value == "" {
		return nil
	}
	u, err := url.Parse(value)
	if err != nil || u.Hostname() == "" || u.User != nil || u.RawQuery != "" || u.Fragment != "" || u.RawPath != "" || (u.Path != "" && u.Path != "/") || (u.Scheme != "http" && u.Scheme != "https") {
		return errors.New("Service Admin origin must be a public HTTP(S) origin without credentials, path, query or fragment")
	}
	ip := net.ParseIP(u.Hostname())
	local := strings.EqualFold(u.Hostname(), "localhost") || ip != nil && ip.IsLoopback()
	if u.Scheme != "https" && !local {
		return errors.New("remote Service Admin origin requires HTTPS")
	}
	return nil
}
func WithBrowserOnboarding(child tea.Model, ctx context.Context, target, origin string) tea.Model {
	if connection, ok := child.(connectionModel); ok && connection.child == nil {
		connection.browserGate = true
		connection.adminOrigin = origin
		return connection
	}
	if target == "" {
		return child
	}
	return browserOnboardingModel{child: child, ctx: ctx, target: strings.TrimRight(target, "/"), origin: origin, width: 80, height: 24, checking: true}
}
func (m browserOnboardingModel) read() tea.Cmd {
	return func() tea.Msg { s, e := api.ReadOnboardingPolicy(m.ctx, m.target); return onboardingRead{s, e} }
}
func (m browserOnboardingModel) Init() tea.Cmd { return m.read() }
func (m browserOnboardingModel) Update(message tea.Msg) (tea.Model, tea.Cmd) {
	if size, ok := message.(tea.WindowSizeMsg); ok {
		m.width, m.height = size.Width, size.Height
		if !m.started {
			m.child, _ = m.child.Update(message)
		}
	}
	if m.started {
		var cmd tea.Cmd
		m.child, cmd = m.child.Update(message)
		return m, cmd
	}
	switch msg := message.(type) {
	case onboardingRead:
		m.checking = false
		m.failed = msg.Err != nil
		if msg.Status.SetupRequired || msg.Status.FirstRunPending {
			m.pending = true
			m.child = clearOnboardingNavigation(m.child)
		} else if msg.Err == nil {
			m.pending = false
		}
		// If public discovery is unsupported, preserve established authenticated startup.
		// Once a pending gate is observed, failure can never clear that gate.
		if !m.pending {
			m.started = true
			return m, m.child.Init()
		}
		return m, tea.Tick(2*time.Second, func(time.Time) tea.Msg { return onboardingTick{} })
	case onboardingTick:
		return m, m.read()
	case tea.KeyMsg:
		if msg.String() == "q" || msg.Type == tea.KeyCtrlC {
			return m, tea.Quit
		}
		if !m.pending {
			m.child = deferOnboardingNavigation(m.child, msg)
		}
	}
	return m, nil
}
func (m browserOnboardingModel) View() string {
	if m.started {
		return m.child.View()
	}
	body := []string{"Checking public first-run policy…"}
	if m.pending {
		body = []string{"Finish first-run setup in your browser.", ""}
		if m.origin != "" {
			body = append(body, "Service Admin: "+m.origin)
		} else {
			body = append(body, "Service Admin setup URL: not reported by Core.", "Use your configured Service Admin browser origin.", "Set --service-admin-origin to display its verified address.")
		}
		body = append(body, "", "Browser owns vault setup and credential acknowledgement.", "Waiting for both public setup gates to clear; resumes automatically.")
	}
	if m.failed {
		body = append(body, "Policy read unavailable; setup completion is unverified.")
	}
	return (ui.Shell{Width: m.width, Height: m.height, Theme: operatorUITheme()}).Render(ui.Screen{Header: "Service Lasso · public setup policy", Breadcrumb: "First-run setup", Body: boundedScreenRows(body, max(1, m.width-4)), GlobalFooter: []string{"q Quit · Ctrl+C"}})
}

// Retain only the existing startup owner's bounded read-only navigation intent.
// No general event queue, credential input or mutation can cross the gate.
func deferOnboardingNavigation(child tea.Model, key tea.KeyMsg) tea.Model {
	switch model := child.(type) {
	case connectionModel:
		if model.child != nil {
			model.child = deferOnboardingNavigation(model.child, key)
		}
		return model
	case operatorModel:
		if model.bootInFlight && model.journey == "overview" && model.navigationLevel() == 1 {
			model.deferNavigationKey(key)
		}
		return model
	}
	return child
}
func clearOnboardingNavigation(child tea.Model) tea.Model {
	switch model := child.(type) {
	case connectionModel:
		model.child = clearOnboardingNavigation(model.child)
		return model
	case operatorModel:
		model.pendingNavigation = nil
		return model
	}
	return child
}
