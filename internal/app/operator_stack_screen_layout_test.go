package app

import (
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type stackProfileConnections struct {
	url string
}

func (s stackProfileConnections) Names() []string { return []string{"default"} }
func (s stackProfileConnections) Current() string { return "default" }
func (s stackProfileConnections) Switch(string) (*api.Client, error) {
	return nil, nil
}
func (s stackProfileConnections) CurrentProfile() api.ConnectionProfile {
	return api.ConnectionProfile{URL: s.url}
}

func assertNoStackNoise(t *testing.T, view string) {
	t.Helper()
	for _, noise := range []string{"Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown", "NEEDS ATTENTION", "L1 · Stack", "LISTEN PORTS", "INBOX UNREAD"} {
		if strings.Contains(view, noise) {
			t.Fatalf("stack screen retained noise %q\n%s", noise, view)
		}
	}
}

func stackRunningFixture() operatorModel {
	m := stackFixture()
	m.width, m.height = 80, 24
	m.connection = "default@127.0.0.1:19881"
	m.services.Rows = []api.OperatorService{
		operatorJourneyService("demo-api"),
		operatorJourneyService("demo-web"),
	}
	m.services.Rows[0].Running = "yes"
	m.services.Rows[0].HealthStatus = "healthy"
	m.services.Rows[1].Running = "no"
	m.services.Rows[1].HealthStatus = "unknown"
	m.acceptPageSelection(m.ticket())
	return m
}

func TestStackScreenLayoutChromeAndFocusSwitching(t *testing.T) {
	t.Setenv("NO_COLOR", "")
	withForcedColor(t, true)
	m := stackRunningFixture()
	raw := m.View()
	plain := ansi.Strip(raw)
	assertNoStackNoise(t, plain)
	lines := strings.Split(plain, "\n")
	if len(lines) != 24 {
		t.Fatalf("height %d", len(lines))
	}
	for _, line := range lines {
		if ansi.StringWidth(line) > 80 {
			t.Fatalf("width overflow %q", line)
		}
	}
	footer := lines[len(lines)-1]
	for _, want := range []string{"SL  Service Lasso", "Stack › Services", "● live · 127.0.0.1:19881"} {
		if !strings.Contains(lines[0], want) {
			t.Fatalf("header missing %q: %q", want, lines[0])
		}
	}
	for _, want := range []string{"╭─ Views", "┬─ ● Services"} {
		if !strings.Contains(lines[1], want) {
			t.Fatalf("top border missing %q: %q", want, lines[1])
		}
	}
	if strings.Count(plain, "╭") != 1 || strings.Count(plain, "╰") != 1 {
		t.Fatalf("expected exactly one outer frame\n%s", plain)
	}
	for _, want := range []string{"▌ 1 Stack", "› Services", "Graph", "2 Fleet", "6 Instances"} {
		if !strings.Contains(plain, want) {
			t.Fatalf("rail missing %q\n%s", want, plain)
		}
	}
	servicesLine, graphLine := "", ""
	for _, line := range lines {
		if strings.Contains(line, "› Services") {
			servicesLine = line
		}
		if strings.Contains(line, "Graph") && strings.Contains(line, "│") {
			graphLine = line
		}
	}
	servicesCol, graphCol := -1, -1
	if servicesLine != "" {
		servicesCol = ansi.StringWidth(servicesLine[:strings.Index(servicesLine, "Services")])
	}
	if graphLine != "" {
		graphCol = ansi.StringWidth(graphLine[:strings.Index(graphLine, "Graph")])
	}
	if servicesLine == "" || graphLine == "" || servicesCol != graphCol {
		t.Fatalf("nested rail words are not aligned (%d/%d):\n%q\n%q", servicesCol, graphCol, servicesLine, graphLine)
	}
	if !strings.Contains(plain, "2 services · 1 running · 1 stopped") {
		t.Fatalf("KPI missing\n%s", plain)
	}
	for _, want := range []string{"NAME", "STATE", "UPTIME", "PORT", "Inspector · demo-api"} {
		if !strings.Contains(plain, want) {
			t.Fatalf("screen missing %q\n%s", want, plain)
		}
	}
	for _, want := range []string{"Enter open", "X stop", "R restart", "Tab pane", ": palette", "? help"} {
		if !strings.Contains(footer, want) {
			t.Fatalf("footer missing %q: %q", want, footer)
		}
	}
	if strings.Contains(footer, "S start") {
		t.Fatalf("running footer offered Start: %q", footer)
	}
	if strings.Count(plain, "? help") != 1 {
		t.Fatal("help hint not confined to the one-line footer")
	}
	if strings.Contains(plain, "[1 Stack]") || strings.Contains(plain, "L1 · Stack") || strings.Contains(plain, "[/]") {
		t.Fatal("retired tab/sub-tab rows remained")
	}

	rawLines := strings.Split(raw, "\n")
	rawFooter := rawLines[len(rawLines)-1]
	if !strings.Contains(rawFooter, "\x1b[") || !strings.Contains(rawFooter, "38;2;84;223;208") {
		t.Fatalf("footer keys are not styled bold accent: %q", rawFooter)
	}
	rawTopServices := rawLines[1]
	rawRow := ""
	for _, line := range rawLines {
		if strings.Contains(ansi.Strip(line), "demo-api") && strings.Contains(ansi.Strip(line), "● running") {
			rawRow = line
			break
		}
	}
	if !strings.Contains(rawTopServices, "38;2;84;223;208") || !strings.Contains(rawRow, "48;2;27;70;80") {
		t.Fatalf("services focus styling missing:\n%q\n%q", rawTopServices, rawRow)
	}

	updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyTab})
	m = updated.(operatorModel)
	rawInspector := m.View()
	plainInspector := ansi.Strip(rawInspector)
	if m.stackPane != 1 || plainInspector == "" {
		t.Fatal("Tab did not focus the Inspector pane")
	}
	assertNoStackNoise(t, plainInspector)
	rawInspectorLines := strings.Split(rawInspector, "\n")
	if strings.Contains(rawInspectorLines[1], "38;2;84;223;208") || !strings.Contains(rawInspectorLines[1], "38;2;150;169;192") {
		t.Fatalf("unfocused Services title is not dimmed: %q", rawInspectorLines[1])
	}
	inspectorSep := ""
	for _, line := range rawInspectorLines {
		if strings.Contains(ansi.Strip(line), "├─ ● Inspector") {
			inspectorSep = line
			break
		}
	}
	if inspectorSep == "" || !strings.Contains(inspectorSep, "38;2;84;223;208") {
		t.Fatalf("focused Inspector separator is not accent: %q", inspectorSep)
	}
	for _, line := range rawInspectorLines {
		if strings.Contains(ansi.Strip(line), "demo-api") && strings.Contains(ansi.Strip(line), "● running") && strings.Contains(line, "48;2;27;70;80") {
			t.Fatal("selection bar remained visible when Inspector was focused")
		}
	}
}

func TestStackScreenAttentionEventsAndInspectorFacts(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	now := time.Date(2026, 12, 18, 10, 0, 0, 0, time.UTC)
	m := stackFixture()
	m.width, m.height = 120, 40
	m.observationClock = func() time.Time { return now }
	m.connection = "default@127.0.0.1:19881"
	m.services.Rows = []api.OperatorService{
		operatorJourneyService("echo-service"),
		operatorJourneyService("demo-web"),
	}
	m.services.Rows[0].Running = "no"
	m.services.Rows[0].HealthStatus = "unhealthy"
	m.services.Rows[1].Running = "yes"
	m.services.Rows[1].HealthStatus = "healthy"
	m.services.Expiry = "2099-12-18T10:00:00.000Z"
	m.acceptPageSelection(m.ticket())
	restarts := int64(3)
	neverRestarted := int64(0)
	incidents := []api.OperatorStackIncident{
		{At: now.Add(-4 * time.Minute).Format(time.RFC3339Nano), ServiceID: "echo-service", Kind: "health_failed"},
		{At: now.Add(-70 * time.Minute).Format(time.RFC3339Nano), ServiceID: "demo-web", Kind: "service_stopped"},
	}
	m.acceptStackRuntime(operatorStackRuntimeLoaded{
		ticket: m.ticket(), ids: []string{"echo-service", "demo-web"}, receipt: now,
		frame: api.OperatorStackRuntimeFrame{
			ObservedAt: now.Format(time.RFC3339Nano),
			Rows: []api.OperatorStackServiceRuntime{
				{ServiceID: "echo-service", RestartCount: &restarts},
				{ServiceID: "demo-web", RestartCount: &neverRestarted},
			},
			Incidents: &incidents,
		},
	})
	view := ansi.Strip(m.View())
	assertNoStackNoise(t, view)
	lines := strings.Split(view, "\n")
	attention := -1
	for i, line := range lines {
		if strings.Contains(line, "▲ 2 needs attention") {
			attention = i
			break
		}
	}
	if attention != len(lines)-2 {
		t.Fatalf("attention line not directly above footer: %d/%d\n%s", attention, len(lines), view)
	}
	for _, want := range []string{"echo-service health check failed", "restarted 3×", "4m ago"} {
		if !strings.Contains(lines[attention], want) {
			t.Fatalf("attention line missing %q: %q", want, lines[attention])
		}
	}
	if !strings.Contains(view, "Recent events") {
		t.Fatalf("tall screen omitted Recent events\n%s", view)
	}
	eventEcho, eventWeb := -1, -1
	eventStart := -1
	for i, line := range lines {
		if strings.Contains(line, "Recent events") {
			eventStart = i
			break
		}
	}
	for i := eventStart + 1; eventStart >= 0 && i < len(lines); i++ {
		line := lines[i]
		if !strings.Contains(line, "│") {
			break
		}
		if strings.Contains(line, "4m ago") && strings.Contains(line, "echo-service") {
			eventEcho = i
		}
		if strings.Contains(line, "1h 10m ago") && strings.Contains(line, "demo-web") {
			eventWeb = i
		}
	}
	if eventEcho < 0 || eventWeb < 0 || eventEcho >= eventWeb {
		t.Fatalf("events not newest first: echo=%d web=%d\n%s", eventEcho, eventWeb, view)
	}
	if !strings.Contains(lines[eventEcho], "4m ago") || !strings.Contains(lines[eventWeb], "1h 10m ago") {
		t.Fatalf("event relative times missing\n%s", view)
	}
	if !strings.Contains(view, "State         ✕ failing") || !strings.Contains(view, "Restarts      3") {
		t.Fatalf("inspector missing failing service facts\n%s", view)
	}

	// Running service with observed runtime facts shows relative times, port
	// and restart count in the inspector and table.
	m.services.Rows[0].Running = "yes"
	m.services.Rows[0].HealthStatus = "healthy"
	m.services.Rows[1].Running = "yes"
	m.services.Rows[1].HealthStatus = "healthy"
	m.acceptPageSelection(m.ticket())
	uptime := int64((2*time.Hour + 14*time.Minute).Milliseconds())
	port := 8443
	m.fleetSignals = fleetSignalState{
		epoch: m.epoch, binding: m.binding, poll: observationPoll{Observed: now}, receipt: now,
		network: api.OperatorPage[api.OperatorNetworkRow]{
			SnapshotID: "network", ExpiresAt: "2099-12-18T10:00:00.000Z",
			Rows: []api.OperatorNetworkRow{{ServiceID: "echo-service", Port: &port, Allocated: true}},
		},
	}
	emptyIncidents := []api.OperatorStackIncident{}
	zero := int64(0)
	m.acceptStackRuntime(operatorStackRuntimeLoaded{
		ticket: m.ticket(), ids: []string{"echo-service", "demo-web"}, receipt: now,
		frame: api.OperatorStackRuntimeFrame{
			ObservedAt: now.Format(time.RFC3339Nano),
			Rows: []api.OperatorStackServiceRuntime{
				{ServiceID: "echo-service", UptimeMS: &uptime, RestartCount: &zero},
				{ServiceID: "demo-web", UptimeMS: &uptime, RestartCount: &zero},
			},
			Incidents: &emptyIncidents,
		},
	})
	view = ansi.Strip(m.View())
	assertNoStackNoise(t, view)
	for _, want := range []string{"Started       2h 14m ago", "Uptime        2h 14m", "Ports         8443", "Restarts      0", "8443", "2h 14m"} {
		if !strings.Contains(view, want) {
			t.Fatalf("inspector/table missing %q\n%s", want, view)
		}
	}
	if strings.Contains(view, "▲ ") {
		t.Fatal("attention line rendered with zero attention items")
	}

	m.width, m.height = 80, 24
	short := ansi.Strip(m.View())
	if strings.Contains(short, "Recent events") {
		t.Fatalf("Recent events rendered at 80x24\n%s", short)
	}
}

func TestStackScreenConnectingOfflineAndFooterHints(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := stackRunningFixture()
	m.width, m.height = 80, 24
	m.connections = stackProfileConnections{url: "http://127.0.0.1:19899"}
	m.connection = "default"
	m.discovery = nil
	m.errorText = ""
	m.headerInbox = fleetSignalState{
		epoch: m.epoch, binding: m.binding, receipt: m.observationTime(),
		inbox: api.OperatorPage[api.OperatorInboxRow]{
			SnapshotID: "inbox", ExpiresAt: "2099-12-18T10:00:00.000Z",
			Rows: []api.OperatorInboxRow{{Status: "unread", Visibility: "visible"}},
		},
	}
	view := ansi.Strip(m.View())
	assertNoStackNoise(t, view)
	for _, want := range []string{"Stack › Services", "◌ Connecting… · 127.0.0.1:19899", "Connecting to Core at 127.0.0.1:19899…", "Retrying every 2s", "▌ 1 Stack", "› Services"} {
		if !strings.Contains(view, want) {
			t.Fatalf("connecting state missing %q\n%s", want, view)
		}
	}
	if strings.Contains(view, "unread") || strings.Contains(view, "● live") {
		t.Fatalf("connecting state leaked live/unread header\n%s", view)
	}
	lines := strings.Split(view, "\n")
	footer := lines[len(lines)-1]
	for _, want := range []string{"F5 retry", ", settings", ": palette", "q quit", "? help"} {
		if !strings.Contains(footer, want) {
			t.Fatalf("offline footer missing %q: %q", want, footer)
		}
	}
	for _, wrong := range []string{"Enter open", "Tab pane", "S start", "X stop", "R restart"} {
		if strings.Contains(footer, wrong) {
			t.Fatalf("offline footer advertised %q: %q", wrong, footer)
		}
	}
	if strings.Contains(view, "services ·") || strings.Contains(view, "NAME") {
		t.Fatal("connecting state rendered KPI or table")
	}

	m.discovery = &api.OperatorDiscovery{}
	m.errorText = "Source unavailable"
	view = ansi.Strip(m.View())
	assertNoStackNoise(t, view)
	for _, want := range []string{"× offline · 127.0.0.1:19899", "Connecting to Core at 127.0.0.1:19899…", "Source unavailable", "F5 retry", "q quit", "? help"} {
		if !strings.Contains(view, want) {
			t.Fatalf("offline state missing %q\n%s", want, view)
		}
	}
	if strings.Contains(view, "unread") {
		t.Fatal("offline state showed unread count")
	}

	m = stackRunningFixture()
	m.discovery.Capabilities = append(m.discovery.Capabilities, api.OperatorCapability{ID: "read_inbox", Availability: api.OperatorAvailability{Supported: true, Available: true}})
	m.fleetSignals = fleetSignalState{}
	m.headerInbox = fleetSignalState{
		epoch: m.epoch, binding: m.binding, receipt: m.observationTime(),
		inbox: api.OperatorPage[api.OperatorInboxRow]{
			SnapshotID: "inbox", ExpiresAt: "2099-12-18T10:00:00.000Z",
			Rows: []api.OperatorInboxRow{
				{Status: "unread", Visibility: "visible"},
				{Status: "unread", Visibility: "visible"},
				{Status: "unread", Visibility: "visible"},
				{Status: "read", Visibility: "visible"},
			},
		},
	}
	if view := ansi.Strip(m.View()); !strings.Contains(view, "● live · 127.0.0.1:19881   3 unread") {
		t.Fatalf("known positive unread count missing from live header\n%s", view)
	}

	// Footer context switches between running and stopped/failing services and
	// keeps the help hint on the final line at narrow widths.
	m = stackRunningFixture()
	view = ansi.Strip(m.View())
	footer = strings.Split(view, "\n")[len(strings.Split(view, "\n"))-1]
	if !strings.Contains(footer, "X stop") || strings.Contains(footer, "S start") {
		t.Fatalf("running footer mismatch: %q", footer)
	}
	m.row = 1
	view = ansi.Strip(m.View())
	footer = strings.Split(view, "\n")[len(strings.Split(view, "\n"))-1]
	if !strings.Contains(footer, "S start") || !strings.Contains(footer, "R restart") || strings.Contains(footer, "X stop") {
		t.Fatalf("stopped footer mismatch: %q", footer)
	}
	m.services.Rows[1].HealthStatus = "unhealthy"
	view = ansi.Strip(m.View())
	footer = strings.Split(view, "\n")[len(strings.Split(view, "\n"))-1]
	if !strings.Contains(footer, "S start") || !strings.Contains(footer, "R restart") || strings.Contains(footer, "X stop") {
		t.Fatalf("failing footer mismatch: %q", footer)
	}
	m.width = 44
	view = ansi.Strip(m.View())
	lines = strings.Split(view, "\n")
	footer = lines[len(lines)-1]
	if ansi.StringWidth(footer) != 44 || !strings.Contains(footer, "? help") {
		t.Fatalf("narrow footer overflow or lost help: %q width=%d", footer, ansi.StringWidth(footer))
	}
}
