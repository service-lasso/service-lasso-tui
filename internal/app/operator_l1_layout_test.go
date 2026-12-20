package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestL1ViewsShareHeaderRailAndOneLineFooter(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	cases := []struct {
		journey, root, sub string
	}{
		{"fleet", "Fleet", ""},
		{"inbox", "Activity", "Inbox"},
		{"queue", "Activity", "Queue"},
		{"audit", "Activity", "Audit"},
		{"catalog", "Catalog", ""},
		{"security", "Admin", "Security"},
		{"mcp", "Admin", "MCP"},
		{"network", "Admin", "Network"},
		{"installed", "Admin", "Installed"},
		{"routes", "Admin", "Routes"},
		{"telemetry", "Admin", "Telemetry"},
		{"secrets_broker", "Admin", "Secrets Broker"},
		{"register", "Admin", "Register"},
		{"instances", "Instances", ""},
	}
	for _, tc := range cases {
		t.Run(tc.journey, func(t *testing.T) {
			m := sharedScreenFixture(tc.journey, "success", 80, 24)
			view := ansi.Strip(m.View())
			lines := strings.Split(view, "\n")
			if len(lines) != 24 {
				t.Fatalf("height %d", len(lines))
			}
			header := lines[0]
			if !strings.Contains(header, "Service Lasso") || !strings.Contains(header, tc.root) {
				t.Fatalf("header missing root %q: %q", tc.root, header)
			}
			if tc.sub != "" && !strings.Contains(header, tc.root+" › "+tc.sub) {
				t.Fatalf("header missing breadcrumb %q: %q", tc.root+" › "+tc.sub, header)
			}
			rootIndex := operatorRoot(tc.journey) + 1
			active := fmt.Sprintf("▌ %d %s", rootIndex, tc.root)
			if !strings.Contains(view, active) {
				t.Fatalf("rail missing active root %q\n%s", active, view)
			}
			if tc.sub != "" && !strings.Contains(view, m.l1RootLabel()+" › "+m.l1SubviewLabel()) {
				t.Fatalf("header subview missing\n%s", view)
			}
			if strings.Count(view, "╭") != 1 || strings.Count(view, "╰") != 1 || !strings.Contains(lines[1], "╭─ Views") {
				t.Fatalf("expected one shared frame\n%s", view)
			}
			footer := lines[len(lines)-1]
			if ansi.StringWidth(footer) > 80 || !strings.Contains(footer, "? help") {
				t.Fatalf("footer is not a one-line help footer: %q", footer)
			}
			for _, stale := range []string{"L1 · ", "[1 Stack]", "actor:?", "Loading... · Runtime · No read loaded for this selection"} {
				if strings.Contains(view, stale) {
					t.Fatalf("stale chrome %q remained\n%s", stale, view)
				}
			}
		})
	}
}

func TestL1StackAndGraphActiveRailItems(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	stack := stackRunningFixture()
	stackView := ansi.Strip(stack.View())
	for _, want := range []string{"Stack › Services", "▌ 1 Stack", "› Services", "Graph", "? help"} {
		if !strings.Contains(stackView, want) {
			t.Fatalf("stack missing %q\n%s", want, stackView)
		}
	}
	graph := stackRunningFixture()
	graph.journey = "graph"
	graph.service = ""
	graph.graph = operatorGraphState{Snapshot: "graph", Complete: true}
	graph.acceptPageSelection(graph.ticket())
	graphView := ansi.Strip(graph.View())
	for _, want := range []string{"Stack › Graph", "▌ 1 Stack", "› Graph", "╭─ Views", "? help"} {
		if !strings.Contains(graphView, want) {
			t.Fatalf("graph missing %q\n%s", want, graphView)
		}
	}
	if strings.Contains(graphView, "L1 · Stack > Graph") || strings.Contains(graphView, "sub-tabs") || strings.Contains(graphView, "actor:?") {
		t.Fatalf("graph retained old chrome\n%s", graphView)
	}
}

func TestL1GraphLoadingAndConnectingUseCalmCentredState(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	loading := sharedScreenFixture("graph", "loading", 80, 24)
	view := ansi.Strip(loading.View())
	if !strings.Contains(view, "Loading Graph…") || !strings.Contains(view, "Stack › Graph") || !strings.Contains(view, "? help") {
		t.Fatalf("graph loading state not calm/centred\n%s", view)
	}
	if strings.Contains(view, "Loading...") || strings.Contains(view, "sub-tabs") {
		t.Fatalf("graph loading retained noise bars\n%s", view)
	}
	offline := stackRunningFixture()
	offline.journey = "graph"
	offline.service = ""
	offline.width, offline.height = 80, 24
	offline.discovery = nil
	offline.errorText = ""
	offline.connections = stackProfileConnections{url: "http://127.0.0.1:19899"}
	offline.connection = "default"
	view = ansi.Strip(offline.View())
	for _, want := range []string{"Stack › Graph", "Connecting to Core at 127.0.0.1:19899…", "Retrying every 2s", "▌ 1 Stack", "› Graph", "? help"} {
		if !strings.Contains(view, want) {
			t.Fatalf("graph connecting missing %q\n%s", want, view)
		}
	}
}

func ansiCellBackgrounds(line string) []string {
	bg := ""
	cells := []string{}
	for i := 0; i < len(line); {
		if line[i] == 0x1b && i+1 < len(line) && line[i+1] == '[' {
			end := i + 2
			for end < len(line) && (line[end] < '@' || line[end] > '~') {
				end++
			}
			if end < len(line) {
				seq := line[i+2 : end]
				if line[end] == 'm' {
					params := strings.Split(seq, ";")
					for p := 0; p < len(params); p++ {
						switch params[p] {
						case "", "0":
							bg = ""
						case "49":
							bg = ""
						case "48":
							if p+4 < len(params) && params[p+1] == "2" {
								bg = "48;2;" + params[p+2] + ";" + params[p+3] + ";" + params[p+4]
								p += 4
							}
						}
					}
				}
				i = end + 1
				continue
			}
		}
		if line[i] < 0x80 {
			cells = append(cells, bg)
			i++
			continue
		}
		// Visible non-ASCII runes are one terminal cell here.
		cells = append(cells, bg)
		_, size := decodeRuneAt(line[i:])
		i += size
	}
	return cells
}

func decodeRuneAt(s string) (rune, int) {
	for _, r := range s {
		return r, len(string(r))
	}
	return 0, 1
}

func TestStackFrameUsesUniformPanelBackgroundWithoutLeaks(t *testing.T) {
	t.Setenv("NO_COLOR", "")
	withForcedColor(t, true)
	const panelBG, focusBG = "48;2;21;34;51", "48;2;27;70;80"
	assertFrameBackground := func(t *testing.T, view string, selectedRow bool) {
		t.Helper()
		lines := strings.Split(view, "\n")
		if len(lines) != 24 {
			t.Fatalf("height %d", len(lines))
		}
		top, bottom := -1, -1
		for i, line := range lines {
			plain := ansi.Strip(line)
			if strings.HasPrefix(plain, "╭") {
				top = i
			}
			if strings.HasPrefix(plain, "╰") {
				bottom = i
			}
		}
		if top < 0 || bottom <= top {
			t.Fatalf("missing frame borders: top=%d bottom=%d\n%s", top, bottom, ansi.Strip(view))
		}
		foundSelected := false
		for i := top; i <= bottom; i++ {
			plain := ansi.Strip(lines[i])
			cells := ansiCellBackgrounds(lines[i])
			if len(cells) != 80 {
				t.Fatalf("row %d width %d: %q", i, len(cells), plain)
			}
			isSelected := selectedRow && strings.Contains(plain, "demo-api") && strings.Contains(plain, "● running")
			hasFocus := false
			for col, bg := range cells {
				if isSelected && bg == focusBG {
					hasFocus = true
					continue
				}
				if bg != panelBG {
					t.Fatalf("row %d col %d background %q (want %q): %q", i, col, bg, panelBG, plain)
				}
			}
			if isSelected {
				foundSelected = true
				if !hasFocus {
					t.Fatalf("selected row missing focus bar: %q", plain)
				}
			}
		}
		if selectedRow && !foundSelected {
			t.Fatalf("selected row not found\n%s", ansi.Strip(view))
		}
	}
	assertFrameBackground(t, stackRunningFixture().View(), true)

	connecting := stackRunningFixture()
	connecting.connections = stackProfileConnections{url: "http://127.0.0.1:19899"}
	connecting.connection = "default"
	connecting.discovery = nil
	connecting.errorText = ""
	assertFrameBackground(t, connecting.View(), false)
}

func TestStackPortCellUsesFirstPortAndCount(t *testing.T) {
	if got := stackPortCell([]string{"8443"}); got != "8443" {
		t.Fatalf("single port = %q", got)
	}
	ports := []string{"19084", "19085", "19086", "19091", "19101", "19111", "19121", "19131", "19141"}
	if got := stackPortCell(ports); got != "19084 +8" {
		t.Fatalf("port count = %q", got)
	}
	row := stackScreenRow{service: api.OperatorService{ServiceID: "demo"}, state: "running", glyph: "●", stateColor: operatorGreen, ports: ports}
	values := stackInspectorRowsForTest(row)
	found := false
	for _, kv := range values {
		if kv.key == "Ports" && kv.value == strings.Join(ports, "/") {
			found = true
		}
	}
	if !found {
		t.Fatalf("inspector lost full ports list: %#v", values)
	}
	lines := stackInspectorLines([]stackInspectorKV{{key: "Ports", value: strings.Join(ports, "/"), color: operatorTextColor}}, 60)
	if len(lines) < 2 {
		t.Fatalf("long ports list not wrapped: %#v", lines)
	}
}

func stackInspectorRowsForTest(row stackScreenRow) []stackInspectorKV {
	m := operatorModel{}
	return m.stackInspectorRows(row, time.Now())
}

func TestStackConnectingErrorWrapsWithoutEllipsis(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	m := stackRunningFixture()
	m.connections = stackProfileConnections{url: "http://127.0.0.1:19899"}
	m.connection = "default"
	m.errorText = "runtime connection failed; check connection and retry reads"
	lines := m.l1ConnectingLines(stackLinkOffline, 60, nil)
	if len(lines) < 3 || len(lines) > 4 {
		t.Fatalf("unexpected connecting line count %d: %#v", len(lines), lines)
	}
	if lines[0].Text != "Connecting to Core at 127.0.0.1:19899…" || lines[1].Text != "Retrying every 2s" {
		t.Fatalf("unexpected connecting lead lines: %#v", lines[:2])
	}
	joined := ""
	for _, line := range lines[2:] {
		if strings.Contains(line.Text, "…") {
			t.Fatalf("raw error was truncated: %q", line.Text)
		}
		joined += line.Text + " "
	}
	if !strings.Contains(joined, "runtime connection failed; check connection and retry reads") {
		t.Fatalf("raw error missing from wrapped lines: %q", joined)
	}
}

func TestStackInspectorFactsAndWideTwoColumnLayout(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	now := time.Date(2026, 12, 18, 10, 0, 0, 0, time.UTC)
	m := stackRunningFixture()
	m.width, m.height = 120, 40
	m.observationClock = func() time.Time { return now }
	m.services.Rows[0].Description = "A long description that should stay on one truncated inspector line"
	m.installed = operatorPageState[api.OperatorInstalledRow]{Rows: []api.OperatorInstalledRow{{ServiceID: "demo-api", InstalledVersion: ptrString("1.2.3")}}}
	uptime := int64((2*time.Hour + 14*time.Minute).Milliseconds())
	port := 8443
	port2 := 9443
	m.fleetSignals = fleetSignalState{
		epoch: m.epoch, binding: m.binding, poll: observationPoll{Observed: now}, receipt: now,
		network: api.OperatorPage[api.OperatorNetworkRow]{SnapshotID: "net", ExpiresAt: "2099-12-18T10:00:00.000Z", Rows: []api.OperatorNetworkRow{
			{ServiceID: "demo-api", Port: &port, Allocated: true},
			{ServiceID: "demo-api", Port: &port2, Allocated: true},
		}},
	}
	zero := int64(0)
	incidents := []api.OperatorStackIncident{}
	m.acceptStackRuntime(operatorStackRuntimeLoaded{ticket: m.ticket(), ids: []string{"demo-api", "demo-web"}, receipt: now,
		frame: api.OperatorStackRuntimeFrame{ObservedAt: now.Format(time.RFC3339Nano), Rows: []api.OperatorStackServiceRuntime{{ServiceID: "demo-api", UptimeMS: &uptime, RestartCount: &zero}, {ServiceID: "demo-web"}}, Incidents: &incidents}})
	view := ansi.Strip(m.View())
	for _, want := range []string{"State", "Health", "Started", "Uptime", "Ports", "Restarts", "Version", "Description", "8443/9443"} {
		if !strings.Contains(view, want) {
			t.Fatalf("inspector missing %q\n%s", want, view)
		}
	}
	// At 120 columns the main area is 100 columns and inspector facts pair up.
	paired := false
	for _, line := range strings.Split(view, "\n") {
		if strings.Contains(line, "State") && strings.Contains(line, "Health") {
			paired = true
		}
	}
	if !paired {
		t.Fatalf("inspector facts not shown in two columns at 120x40\n%s", view)
	}
	if strings.Contains(view, "A long description that should stay on one truncated inspector line\n") {
		t.Fatal("description was not truncated to one line")
	}
}

func ptrString(v string) *string { return &v }

func TestL1ActivityTablesUseRelativeTimes(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	now := time.Date(2026, 12, 17, 12, 0, 0, 0, time.UTC)
	for _, tc := range []struct {
		journey  string
		wantTime string
	}{
		{"inbox", "4m ago"},
		{"queue", "2h ago"},
		{"audit", "2d ago"},
	} {
		t.Run(tc.journey, func(t *testing.T) {
			m := sharedScreenFixture(tc.journey, "success", 80, 24)
			m.observationClock = func() time.Time { return now }
			switch tc.journey {
			case "inbox":
				m.inbox.Rows[0].CreatedAt = now.Add(-4 * time.Minute).Format(time.RFC3339)
			case "queue":
				m.queue.Rows[0].CreatedAt = now.Add(-2 * time.Hour).Format(time.RFC3339)
				m.queue.Rows[0].Status = "open"
			case "audit":
				m.audit.Rows[0].Time = now.Add(-48 * time.Hour).Format(time.RFC3339)
			}
			view := ansi.Strip(m.View())
			if !strings.Contains(view, tc.wantTime) || !strings.Contains(view, "MESSAGE") {
				t.Fatalf("activity row missing relative time %q\n%s", tc.wantTime, view)
			}
			if strings.Contains(view, "2026-12-17T") || strings.Contains(view, "2026-12-15T") {
				t.Fatalf("activity view retained raw ISO timestamp\n%s", view)
			}
		})
	}
}
