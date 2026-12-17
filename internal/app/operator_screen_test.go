package app

import (
	"context"
	"encoding/json"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

type shellGoldenTB struct{ testing.TB }

func (t shellGoldenTB) Name() string { return "golden/" + t.TB.Name() }

func sharedScreenFixture(journey, state string, width, height int) operatorModel {
	m := dashboardTestModel()
	m.journey = journey
	m.width = width
	m.height = height
	m.connection = "scratch"
	m.service = ""
	ready := api.OperatorAvailability{Supported: true, Available: true}
	if operatorJourneyNeedsService(journey) {
		m.service = "demo-api"
	}
	m.fleet = fleetAppFixture(true, false)
	m.inbox = operatorPageState[api.OperatorInboxRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorInboxRow{{ServiceID: "demo-api", Source: "runtime", Kind: "system", Status: "unread", Visibility: "visible", CreatedAt: "2026-12-14T20:00:00Z", Summary: "Runtime observation available"}}}
	m.queue = operatorPageState[api.OperatorQueueRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorQueueRow{{ServiceID: "demo-api", Kind: "failed_check", Status: "pending", CreatedAt: "2026-12-14T22:00:00Z", Summary: "Review failed check"}}}
	m.audit = operatorPageState[api.OperatorAuditRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorAuditRow{{Time: "2026-12-13T00:00:00Z", Actor: "local-token", Action: "read", Status: "success", Integrity: "verified", Summary: "Observed read"}}}
	m.security = operatorPageState[api.OperatorSecurityRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorSecurityRow{{Policy: &api.OperatorSecurityPolicy{RemoteAuthRequired: true, CredentialsAcknowledged: true}}, {Actor: &api.OperatorSecurityActor{ActorKind: "local-token", Permissions: []string{"workspace:read", "security:manage"}}}}}
	m.secretsBroker = operatorPageState[api.OperatorSecretsBrokerRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorSecretsBrokerRow{{RowID: "demo/public-reference", Provider: "vault", Namespace: "demo", Ref: "demo/public-reference", Status: "present", ServiceIDs: []string{"demo-api"}}}}
	m.routes = operatorPageState[api.OperatorRoutesRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorRoutesRow{{ServiceID: "demo-api", Label: "HTTP", Kind: "endpoint", Protocol: ptrScreen("http"), State: "available", Exposure: "local"}}}
	m.catalog = operatorPageState[api.OperatorCatalogRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorCatalogRow{{PackageID: "demo-package", DisplayName: "Demo package", Category: "tools", Approved: true}}}
	m.instances = operatorPageState[api.OperatorInstanceRow]{Snapshot: "snapshot", Complete: true, Expiry: "2100-01-01T00:00:00.000Z", Rows: []api.OperatorInstanceRow{{Name: "Scratch runtime", ID: "sl_0123456789abcdef", Status: "running"}}}
	m.config = &api.OperatorConfigForm{ServiceID: m.service, Availability: ready, Fields: []api.OperatorField{{Selector: "PORT", Type: "integer", Value: json.RawMessage("18080"), Availability: ready}, {Selector: "ENABLED", Type: "boolean", Value: json.RawMessage("true"), Readonly: true, Availability: ready}}}
	m.lifecycle = &api.OperatorLifecycleAvailability{ServiceID: m.service, Availability: ready, Capabilities: []api.OperatorCapability{{ID: "service_start", Availability: ready}, {ID: "service_stop", Availability: ready}}}
	m.setup = &api.OperatorSetupForm{ServiceID: m.service, Availability: ready, Steps: []api.OperatorSetupStep{{StepID: "prepare", Description: "Prepare owned service", Availability: ready, Status: ptrScreen("never_run")}}}
	m.actions = &api.OperatorActionForm{ServiceID: m.service, Availability: ready, Actions: []api.OperatorAction{{ActionID: "inspect", Description: "Read owned marker", Availability: ready}}}
	m.removal = &api.OperatorRemovalForm{ServiceID: m.service, Availability: ready, Categories: []api.OperatorRemovalCategory{{Code: "data", Disposition: "retain"}, {Code: "runtime", Disposition: "remove"}}}
	m.updates = &api.OperatorUpdateForm{ServiceID: m.service, Availability: ready, Mode: "manual", RunningService: "no", CheckStatus: "not_checked"}
	if journey == "detail" {
		detail := serviceDetailsModel(width, height)
		detail.service = "demo-api"
		detail.detail.Summary.ServiceID = "demo-api"
		detail.detail.Summary.DisplayName = "Demo API"
		m.detail = detail.detail
	}
	if journey == "logs" {
		logs := logsViewTestModel()
		m.logs = logs.logs
		m.logs.Expiry = "2100-01-01T00:00:00.000Z"
		m.service = logs.service
	}
	switch state {
	case "loading":
		m.loading = true
	case "error":
		m.errorText = "Source unavailable; retained observation needs refresh"
	case "stale":
		m.services.Stale = true
		m.inbox.Stale = true
		m.queue.Stale = true
		m.audit.Stale = true
		m.security.Stale = true
		m.routes.Stale = true
		m.catalog.Stale = true
		m.instances.Stale = true
		m.logs.Stale = true
		m.warning = "Stale retained observation; refresh required"
	case "empty":
		m.services.Rows = nil
		m.fleet = nil
		m.inbox.Rows = nil
		m.queue.Rows = nil
		m.audit.Rows = nil
		m.security.Rows = nil
		m.secretsBroker.Rows = nil
		m.routes.Rows = nil
		m.catalog.Rows = nil
		m.instances.Rows = nil
		m.logs.Rows = nil
		m.config.Fields = nil
		m.lifecycle = nil
		m.setup = nil
		m.actions = nil
		m.removal = nil
		m.updates = nil
		m.detail = nil
	}
	m.serviceSecurity = m.security
	m.serviceBroker = m.secretsBroker
	m.acceptPageSelection(m.ticket())
	at := time.Date(2026, time.December, 15, 0, 0, 0, 0, time.UTC)
	m.observationClock = func() time.Time { return at }
	p := observationPoll{Observed: at, Displayed: at, RetentionAllowed: true}
	if journey == "overview" {
		m.overviewObservedAt = at
	}
	switch state {
	case "loading":
		p = observationPoll{}
	case "stale", "error":
		p.Observed = at.Add(-12 * time.Second)
		p.Displayed = p.Observed
		p.Failures = 1
		p.Due = at.Add(4 * time.Second)
		if journey == "overview" {
			m.overviewObservedAt = p.Observed
		}
		m.markFormReadFailed()
	}
	m.setObservation(m.observationScope(), p)
	return m
}
func ptrScreen(s string) *string { return &s }

func TestSharedScreenGoldens(t *testing.T) {
	withForcedColor(t, false)
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault); SetOperatorASCII(false) })
	for _, theme := range []string{"dark", "light", "mono"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			for _, state := range []string{"loading", "empty", "stale", "error", "success"} {
				t.Run(fmt.Sprintf("%s/%dx%d/%s", theme, size[0], size[1], state), func(t *testing.T) {
					if theme == "mono" {
						t.Setenv("NO_COLOR", "1")
					} else {
						_ = SetOperatorTheme(theme)
					}
					screens := []string{}
					for _, journey := range operatorViews {
						m := sharedScreenFixture(journey, state, size[0], size[1])
						view := ansi.Strip(m.View())
						assertScreenBounds(t, view, size[0], size[1])
						screens = append(screens, "=== "+journey+" ===\n"+view)
					}
					teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(screens, "\n\n")))
				})
			}
		}
	}
}
func assertScreenBounds(t *testing.T, view string, width, height int) {
	t.Helper()
	lines := strings.Split(view, "\n")
	if len(lines) > height {
		t.Fatalf("height overflow %d>%d", len(lines), height)
	}
	for _, line := range lines {
		if ansi.StringWidth(line) > width {
			t.Fatalf("width overflow %q", line)
		}
	}
}
func TestSharedScreenResizeAndASCII(t *testing.T) {
	withForcedColor(t, false)
	SetOperatorASCII(true)
	t.Cleanup(func() { SetOperatorASCII(false) })
	for width := 60; width <= 220; width += 5 {
		for height := 20; height <= 60; height += 4 {
			for _, journey := range operatorViews {
				m := sharedScreenFixture(journey, "success", width, height)
				view := m.View()
				assertScreenBounds(t, view, width, height)
				if strings.ContainsAny(view, "╭╮╰╯┌┐└┘│─●○▲■✕━▌█▁▂▃▄▅▆▇←→↑↓−·×") {
					t.Fatalf("non-ASCII chrome %s at %dx%d", journey, width, height)
				}
			}
		}
	}
}
func TestStructuredPresentationPreservesSemanticRows(t *testing.T) {
	for _, journey := range []string{"config", "inbox", "queue", "audit"} {
		m := sharedScreenFixture(journey, "success", 80, 24)
		before := strings.Join(m.rowLines(), "\n")
		view := m.View()
		if before != strings.Join(m.rowLines(), "\n") {
			t.Fatal("render changed semantic rows")
		}
		for _, heading := range map[string][]string{"config": {"NAME", "VALUE", "TYPE", "STATE"}, "inbox": {"TIME", "SOURCE", "MESSAGE", "STATE"}, "queue": {"TIME", "SOURCE", "MESSAGE", "STATE"}, "audit": {"TIME", "SOURCE", "MESSAGE", "STATE"}}[journey] {
			if !strings.Contains(view, heading) {
				t.Fatalf("missing %s", heading)
			}
		}
	}
}

func TestFleetInspectorKeepsCompleteObservedReasons(t *testing.T) {
	withForcedColor(t, false)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := sharedScreenFixture("fleet", "success", size[0], size[1])
		blocked, already := "dependency_blocked", "no_mutation_required"
		m.fleet.MutationBindings[0].Availability = api.OperatorAvailability{Supported: true, ReasonCode: &blocked}
		m.fleet.MutationBindings[1].Availability = api.OperatorAvailability{Supported: true, ReasonCode: &already}
		for row := 0; row < 2; row++ {
			m.row = row
			view := m.View()
			for _, want := range []string{"dependencies blocked", "already in requested state", "Scope: runtime", "Effect:", "Fleet actions", "Selected action"} {
				if !strings.Contains(view, want) {
					t.Fatalf("%dx%d missing %q: %s", size[0], size[1], want, ansi.Strip(view))
				}
			}
		}
	}
}

func sharedTaskFixtures(width, height int) map[string]operatorModel {
	edit := sharedScreenFixture("config", "success", width, height)
	edit.navigationTaskOpen = true
	edit.draft = operatorDraft{Dirty: true, Action: "config_patch", Service: edit.service, Text: "18081", Cursor: 5, Fields: edit.config.Fields}
	confirm := sharedScreenFixture("lifecycle", "success", width, height)
	confirm.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: confirm.service, DisplayName: "Demo API", Running: "yes", HealthStatus: "healthy"}}
	confirm.pageSelections["detail"] = operatorPageSelection{Epoch: confirm.epoch, Service: confirm.service, Binding: confirm.binding}
	confirm.navigationTaskOpen = true
	phrase, id, expiry := "confirm service-start 0123456789abcdef0123456789abcdef", "confirmation", "2100-01-01T00:00:00.000Z"
	confirm.draft = operatorDraft{Dirty: true, Action: "service_start", Service: confirm.service, Preview: &api.OperatorPreview{PlanID: "plan", ServiceID: confirm.service, ActionID: "service_start", DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch", Targets: []string{confirm.service}, Effects: []string{"start_runtime"}, Availability: api.OperatorAvailability{Supported: true, Available: true}, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expiry}, ExpiresAt: expiry}}
	help := sharedScreenFixture("detail", "success", width, height)
	help.helpOpen = true
	palette := sharedScreenFixture("overview", "success", width, height)
	palette.palette = &operatorPalette{Query: "Fleet", Items: []operatorPaletteItem{{Label: "L1 · Fleet", Journey: "fleet", Search: "Fleet"}}}
	terminal := sharedScreenFixture("detail", "success", width, height)
	screen := newTerminalScreen(height-5, width-2)
	screen.feed([]byte("\x1b[32mOwned terminal observation\x1b[0m\r\nRead-only attachment; no input authorization"))
	terminal.terminal = &operatorTerminalViewState{attached: true, attachment: &operatorTerminalAttachment{screen: screen}}
	pinned := sharedScreenFixture("lifecycle", "success", width, height)
	pinned.service = "@tui"
	pinned.pinnedRelease = &operatorPinnedRelease{Ticket: pinned.ticket(), CurrentTag: "old", CandidateTag: "new"}
	return map[string]operatorModel{"pinned-release": pinned, "config-edit": edit, "guarded-confirmation": confirm, "help": help, "palette": palette, "terminal-read-only": terminal}
}
func TestSharedScreenANSIAndTaskGoldens(t *testing.T) {
	withForcedColor(t, true)
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })
	rawByTheme := map[string]string{}
	for _, theme := range []string{"dark", "light", "high-contrast", "mono"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			t.Run(fmt.Sprintf("%s/%dx%d", theme, size[0], size[1]), func(t *testing.T) {
				t.Setenv("NO_COLOR", "")
				selected := theme
				if theme == "mono" {
					t.Setenv("NO_COLOR", "1")
					selected = "dark"
				}
				if err := SetOperatorTheme(selected); err != nil {
					t.Fatal(err)
				}
				views := []string{}
				for _, journey := range []string{"overview", "fleet", "security", "routes", "config", "inbox", "lifecycle", "setup", "declared_actions", "removal", "logs"} {
					m := sharedScreenFixture(journey, "success", size[0], size[1])
					raw := m.View()
					if theme == "mono" && strings.Contains(raw, "\x1b[") {
						t.Fatal("NO_COLOR emitted ANSI")
					}
					if theme != "mono" && !strings.Contains(raw, "\x1b[") {
						t.Fatalf("%s did not exercise color", journey)
					}
					assertScreenBounds(t, raw, size[0], size[1])
					views = append(views, "=== "+journey+" ===\n"+raw)
				}
				tasks := sharedTaskFixtures(size[0], size[1])
				for _, name := range []string{"config-edit", "guarded-confirmation", "help", "palette", "terminal-read-only", "pinned-release"} {
					m := tasks[name]
					raw := m.View()
					if theme == "mono" && strings.Contains(raw, "\x1b[") {
						t.Fatalf("NO_COLOR task %s emitted ANSI", name)
					}
					assertScreenBounds(t, raw, size[0], size[1])
					views = append(views, "=== "+name+" ===\n"+raw)
				}
				joined := strings.Join(views, "\n\n")
				teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(joined))
				rawByTheme[fmt.Sprintf("%s/%d", theme, size[0])] = joined
			})
		}
	}
	for _, width := range []int{80, 120} {
		dark := rawByTheme[fmt.Sprintf("dark/%d", width)]
		light := rawByTheme[fmt.Sprintf("light/%d", width)]
		mono := rawByTheme[fmt.Sprintf("mono/%d", width)]
		if dark == light || dark == mono || light == mono {
			t.Fatal("theme variants produced identical rendered output")
		}
	}
}

func TestSecurityCompactPolicyAndActorStayVisible(t *testing.T) {
	withForcedColor(t, false)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := sharedScreenFixture("security", "success", size[0], size[1])
		m.security.Rows[0].Policy.RemoteAuthRequired = false
		m.security.Rows[0].Policy.LocalTokenConfigured = true
		view := m.View()
		for _, want := range []string{"Current actor: local-token", "Runtime policy", "Remote authentication required: no", "Local token configured: yes", "Effective grants", "workspace:read"} {
			if !strings.Contains(view, want) {
				t.Fatalf("missing %q at %dx%d: %s", want, size[0], size[1], view)
			}
		}
	}
}

func TestFleetTaskBreadcrumbUsesBoundActionOnly(t *testing.T) {
	for _, action := range []string{api.OperatorStartAll, api.OperatorStopAll, api.OperatorReload, api.OperatorSetAutostart} {
		m := sharedScreenFixture("fleet", "success", 80, 24)
		m.navigationTaskOpen = true
		m.draft = operatorDraft{Dirty: true, Scope: api.OperatorRuntimeScope, Action: action}
		label := fleetActionLabel(action, false)
		if action == api.OperatorSetAutostart {
			label = "Automatic startup"
		}
		if got := m.navigationBreadcrumb(); got != "L3 · Fleet > "+label {
			t.Fatalf("wrong action breadcrumb %q", got)
		}
	}
	m := sharedScreenFixture("fleet", "success", 80, 24)
	m.navigationTaskOpen = true
	m.draft = operatorDraft{Dirty: true, Scope: api.OperatorRuntimeScope, Action: "arbitrary row content"}
	if strings.Contains(m.navigationBreadcrumb(), "arbitrary") {
		t.Fatal("unadmitted row text became breadcrumb authority")
	}
}

func TestPaletteSharedShellKeepsWrappedDestinationKey(t *testing.T) {
	withForcedColor(t, false)
	m := sharedScreenFixture("overview", "success", 80, 24)
	m.palette = &operatorPalette{Items: []operatorPaletteItem{{Label: strings.Repeat("Long destination ", 9), Journey: "fleet", Search: "fleet"}}}
	hint := m.paletteKeys(m.palette.Items[0])
	if hint == "" {
		t.Fatal("fixture lacks admitted destination key")
	}
	view := m.View()
	if !strings.Contains(view, strings.TrimSpace(hint)) || strings.Contains(view, "…") {
		t.Fatalf("destination hint truncated: %s", view)
	}
	assertScreenBounds(t, view, 80, 24)
	if m.palette.Selected != 0 {
		t.Fatal("render changed logical selection")
	}
}

func paletteRootReadFixture(t *testing.T) (operatorModel, <-chan string) {
	t.Helper()
	requests := make(chan string, 1)
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		requests <- r.Method
		w.WriteHeader(http.StatusForbidden)
	}))
	t.Cleanup(server.Close)
	m := sharedScreenFixture("overview", "success", 80, 24)
	m.ctx = context.Background()
	m.client, _ = api.NewClient(server.URL, server.Client(), "palette-fixture")
	seen := map[string]bool{}
	for _, journey := range operatorViews {
		capability := operatorReadCapability(journey)
		if capability != "" && !seen[capability] {
			seen[capability] = true
			m.discovery.Capabilities = append(m.discovery.Capabilities, api.OperatorCapability{ID: capability, Availability: api.OperatorAvailability{Supported: true, Available: true}})
		}
	}
	return m, requests
}
func TestPaletteRootPeerLabelAndActualTargetDepthAgree(t *testing.T) {
	withForcedColor(t, false)
	for _, journey := range []string{"inbox", "queue", "audit", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "register"} {
		t.Run(journey, func(t *testing.T) {
			m, requests := paletteRootReadFixture(t)
			m.openPalette()
			matches := m.palette.matches()
			selected := -1
			for i, item := range matches {
				if item.Journey == journey && item.Service == "" {
					selected = i
					if !strings.HasPrefix(item.Label, "L1 · ") {
						t.Fatalf("%s mislabeled %q", journey, item.Label)
					}
					break
				}
			}
			if selected < 0 {
				t.Fatalf("no palette destination %s", journey)
			}
			m.palette.Selected = selected
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if cmd == nil || m.journey != journey || m.navigationLevel() != 1 || m.navigationParent != nil || m.service != "" || m.draft.Dirty {
				t.Fatalf("%s escaped L1/read-only route", journey)
			}
			label := operatorViewLabel(journey)
			for _, section := range m.navigationPeers() {
				if m.navigationSectionCurrent(section) {
					label = section.Label
				}
			}
			view := m.View()
			if !strings.Contains(m.navigationBreadcrumb(), "L1 · ") || !strings.Contains(view, "▌ ") || !strings.Contains(view, m.l1RootLabel()+" › "+m.l1SubviewLabel()) || !strings.Contains(view, "? help") {
				t.Fatalf("%s lost L1 chrome/peer %s", journey, label)
			}
			cmd()
			if method := <-requests; method != "GET" {
				t.Fatalf("palette dispatched %s", method)
			}
		})
	}
	for _, journey := range []string{"detail", "lifecycle", "config"} {
		t.Run(journey, func(t *testing.T) {
			m, requests := paletteRootReadFixture(t)
			m.openPalette()
			selected := -1
			for i, item := range m.palette.matches() {
				if item.Journey == journey && item.Service != "" {
					selected = i
					break
				}
			}
			if selected < 0 {
				t.Fatal("service destination absent")
			}
			m.palette.Selected = selected
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if cmd == nil || m.navigationLevel() != 2 || m.navigationParent == nil || m.service == "" || m.draft.Dirty {
				t.Fatal("service target lost L2/read-only route")
			}
			cmd()
			if method := <-requests; method != "GET" {
				t.Fatal("service target dispatched mutation")
			}
		})
	}
}

func TestSecurityPermissionIdentifierRemainsWholeInCompactTable(t *testing.T) {
	withForcedColor(t, false)
	m := sharedScreenFixture("security", "success", 80, 24)
	m.security.Rows = append(m.security.Rows, api.OperatorSecurityRow{Permission: &api.OperatorSecurityPermission{PermissionID: "broker:resolve-scoped", Label: "Scoped broker resolution", Markers: []string{"elevated"}}})
	m.row = m.rowCount() - 1
	view := m.View()
	for _, want := range []string{"Permission:", "broker:resolve-scoped"} {
		if !strings.Contains(view, want) {
			t.Fatalf("permission identity hidden: %s", view)
		}
	}
	assertScreenBounds(t, view, 80, 24)
}

func TestFleetSettledBreadcrumbKeepsAdmittedRuntimeAction(t *testing.T) {
	withForcedColor(t, false)
	m := sharedScreenFixture("fleet", "success", 80, 24)
	m.navigationTaskOpen = true
	m.navigationParent = &operatorNavigationFrame{Journey: "fleet", Row: 1}
	outcome := "succeeded"
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "durable-runtime-stop", Scope: api.OperatorRuntimeScope, ActionID: api.OperatorStopAll, Status: "succeeded", Phase: "completed", Outcome: &outcome, Targets: []string{"dependent", "dependency"}}}
	before := m.operation.Operation
	if got := m.navigationBreadcrumb(); got != "L3 · Fleet > Stop all" {
		t.Fatalf("settled action lost: %s", got)
	}
	view := m.View()
	for _, want := range []string{"L3 · Fleet > Stop all", "durable-runtime-stop", "runtime_stop_all succeeded/completed", "dependent, dependency"} {
		if !strings.Contains(view, want) {
			t.Fatalf("settled result lost %q", want)
		}
	}
	if m.operation.Operation.OperationID != before.OperationID || m.operation.Operation.ActionID != before.ActionID || m.operation.Operation.Status != before.Status || strings.Join(m.operation.Operation.Targets, ",") != strings.Join(before.Targets, ",") {
		t.Fatal("breadcrumb changed operation authority")
	}
	m.navigationTaskOpen = false
	if strings.HasPrefix(m.navigationBreadcrumb(), "L3") {
		t.Fatal("result label escaped task presentation")
	}
}

func assertOrderedBottomFooters(t *testing.T, m operatorModel, view string) {
	t.Helper()
	lines := strings.Split(ansi.Strip(view), "\n")
	if len(lines) != m.height {
		t.Fatalf("height budget %d/%d", len(lines), m.height)
	}
	last := -1
	for _, hint := range m.shellFooterLines() {
		found := -1
		for i, line := range lines {
			if strings.TrimSpace(line) == strings.TrimSpace(hint) {
				found = i
				break
			}
		}
		if found <= last {
			t.Fatalf("footer out of source order: %q at %d after %d\n%s", hint, found, last, view)
		}
		last = found
	}
	if last != m.height-1 || !strings.Contains(lines[last], "Ctrl+C") {
		t.Fatal("global recovery is not at terminal bottom")
	}
}
func TestCompactShellKeepsContextRowsBeforeGlobalsAndSafetyBody(t *testing.T) {
	withForcedColor(t, false)
	for _, journey := range []string{"config", "routes", "security"} {
		m := sharedScreenFixture(journey, "success", 80, 24)
		if journey == "config" {
			for i := 0; i < 40; i++ {
				m.config.Fields = append(m.config.Fields, api.OperatorField{Selector: fmt.Sprintf("field-%d", i), Type: "boolean", Value: json.RawMessage("true"), Availability: api.OperatorAvailability{Available: true}})
			}
		}
		if journey == "routes" {
			m.routes.Next = ptrScreen("next-page")
			m.routes.Complete = false
			for i := 0; i < 30; i++ {
				m.routes.Rows = append(m.routes.Rows, api.OperatorRoutesRow{ServiceID: "demo-api", Label: fmt.Sprintf("route-%d", i), State: "active"})
			}
		}
		if journey == "security" {
			m.security.Next = ptrScreen("next-page")
			m.security.Complete = false
		}
		if len(m.shellFooterLines()) < 3 {
			t.Fatalf("%s fixture lacks both context rows: %v", journey, m.shellFooterLines())
		}
		view := m.View()
		if m.serviceSectionChrome() {
			lines := strings.Split(ansi.Strip(view), "\n")
			footer := lines[len(lines)-1]
			groups, help := m.serviceFooterParts(80)
			for _, group := range groups {
				if !strings.Contains(footer, group) {
					t.Fatalf("service footer omitted %q: %q", group, footer)
				}
			}
			if help != "" && !strings.HasSuffix(footer, help) {
				t.Fatalf("service footer help not right aligned: %q", footer)
			}
		} else {
			lines := strings.Split(ansi.Strip(view), "\n")
			footer := lines[len(lines)-1]
			if !strings.Contains(footer, "? help") || strings.Contains(footer, "Ctrl+C") {
				t.Fatalf("L1 footer is not a single contextual help line: %q", footer)
			}
		}
	}
	editor := sharedScreenFixture("config", "success", 80, 24)
	for i := 0; i < 50; i++ {
		editor.config.Fields = append(editor.config.Fields, api.OperatorField{Selector: fmt.Sprintf("more-%d", i), Type: "boolean", Availability: api.OperatorAvailability{Available: true}})
	}
	editor.navigationTaskOpen = true
	editor.custodyWarning = "keep original custody"
	editor.draft = operatorDraft{Dirty: true, Action: "config_patch", Selector: "PORT", Text: "retained original draft", Cursor: 23}
	view := editor.View()
	for _, want := range []string{"keep original custody", "retained original draft"} {
		if !strings.Contains(view, want) {
			t.Fatalf("important editor line lost %q", want)
		}
	}
	lines := strings.Split(ansi.Strip(view), "\n")
	if len(lines) != editor.height {
		t.Fatalf("service editor height %d/%d", len(lines), editor.height)
	}
	footer := lines[len(lines)-1]
	groups, help := editor.serviceFooterParts(80)
	if strings.Contains(footer, "Ctrl+C") {
		t.Fatalf("service editor footer showed unbounded global: %q", footer)
	}
	for _, group := range groups {
		if !strings.Contains(footer, group) {
			t.Fatalf("service editor footer omitted %q: %q", group, footer)
		}
	}
	if help != "" && !strings.HasSuffix(footer, help) {
		t.Fatalf("service editor help not right aligned: %q", footer)
	}
	outcome := "succeeded"
	operation := sharedScreenFixture("fleet", "success", 80, 24)
	operation.navigationTaskOpen = true
	operation.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "mcp-operation-01234567-0123-0123-0123-0123456789ab", Scope: api.OperatorRuntimeScope, ActionID: api.OperatorStopAll, Status: "succeeded", Phase: "completed", Outcome: &outcome, Targets: []string{"dependent", "dependency"}}}
	view = operation.View()
	for _, want := range []string{operation.operation.Operation.OperationID, "runtime_stop_all succeeded/completed", "Targets: dependent, dependency"} {
		if !strings.Contains(view, want) {
			t.Fatalf("important operation line lost %q", want)
		}
	}
	assertOrderedBottomFooters(t, operation, view)
}

func TestServiceContentPaneContract(t *testing.T) {
	withForcedColor(t, false)
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })

	access := sharedScreenFixture("service_access", "success", 80, 24)
	view := ansi.Strip(access.View())
	for _, want := range []string{"╭ demo-api ", "Service access", "ACTOR", "SERVICE GRANTS", "local-token", "Unreported", "Runtime permissions", "workspace:read", "security:manage", "Snapshot complete"} {
		if !strings.Contains(view, want) {
			t.Fatalf("Access missing %q:\n%s", want, view)
		}
	}
	for _, unwanted := range []string{"demo-api · —", "Unknown", "Expires:", "Service-specific grants:"} {
		if strings.Contains(view, unwanted) {
			t.Fatalf("Access retained %q:\n%s", unwanted, view)
		}
	}
	for _, line := range strings.Split(view, "\n") {
		if strings.Contains(line, "│ >") || strings.Contains(line, "│>") {
			t.Fatalf("Access rendered a row cursor: %q", line)
		}
	}

	overview := ansi.Strip(sharedScreenFixture("detail", "success", 80, 24).View())
	for _, unwanted := range []string{"╭ Status", "│╭", "│╰", "unknown", "version unavailable", "not reported by Core", "PID/start/run ID:"} {
		if strings.Contains(overview, unwanted) {
			t.Fatalf("Overview retained %q:\n%s", unwanted, overview)
		}
	}
	if !strings.Contains(overview, "Action availability is not reported.") {
		t.Fatalf("Overview did not state unreported actions truthfully:\n%s", overview)
	}
	for _, falseClaim := range []string{"Start, stop and restart are not supported", "unsupported by this runtime"} {
		if strings.Contains(overview, falseClaim) {
			t.Fatalf("Overview retained false action claim %q:\n%s", falseClaim, overview)
		}
	}
	if strings.Count(overview, "Recent logs") != 1 {
		t.Fatalf("Overview duplicated Recent logs heading and label:\n%s", overview)
	}

	secrets := sharedScreenFixture("service_secrets", "success", 80, 24)
	secrets.serviceBroker.Rows[0].Ref = "demo/" + strings.Repeat("segment-", 8) + "reference"
	secretsView := ansi.Strip(secrets.View())
	for _, want := range []string{"Service secrets", "Reference", "Provider", "Namespace", "Status", "Snapshot complete"} {
		if !strings.Contains(secretsView, want) {
			t.Fatalf("Secrets missing %q:\n%s", want, secretsView)
		}
	}
	if strings.Contains(secretsView, "…") || strings.Contains(secretsView, "not reported by Cor") {
		t.Fatalf("Secrets truncated content:\n%s", secretsView)
	}

	noticed := sharedScreenFixture("service_access", "success", 80, 24)
	noticed.errorText = "Read error"
	noticed.warning = "Retained warning"
	noticed.custodyWarning = "Storage custody notice"
	noticed.terminalRefreshWarning = "Refresh warning"
	noticed.fieldErrors = []api.OperatorFieldError{{Selector: "PORT", Code: "source_unavailable"}}
	noticeView := ansi.Strip(noticed.View())
	for _, want := range []string{"╭ demo-api ", "Service access", "Error: Read error", "Notice: Retained warning", "Storage custody: Storage custody notice", "Original service refresh failed: Refresh warning", "PORT:"} {
		if !strings.Contains(noticeView, want) {
			t.Fatalf("generic L2 frame dropped %q:\n%s", want, noticeView)
		}
	}
}
