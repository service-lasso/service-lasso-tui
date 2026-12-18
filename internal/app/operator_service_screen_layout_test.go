package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func serviceSectionGoldenFixture(t *testing.T, section operatorSection, width, height int, running, health string) operatorModel {
	t.Helper()
	now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
	m := serviceDetailsModel(width, height)
	m.journey = section.Journey
	m.navigationSectionMode(section)
	m.detail.Summary.Running = running
	m.detail.Summary.HealthStatus = health
	m.observationClock = func() time.Time { return now }
	m.acceptPageSelection(m.ticket())
	m.setObservation(m.observationScope(), observationPoll{Observed: now, Displayed: now})
	return m
}

func TestServiceSectionGoldenFrames(t *testing.T) {
	t.Setenv("NO_COLOR", "1")
	withForcedColor(t, false)
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		for _, state := range []struct {
			name, running, health string
		}{
			{"stopped", "no", "unknown"},
			{"running", "yes", "healthy"},
		} {
			t.Run(fmt.Sprintf("%s/%dx%d", state.name, size[0], size[1]), func(t *testing.T) {
				frames := []string{}
				for _, section := range operatorServiceSections {
					m := serviceSectionGoldenFixture(t, section, size[0], size[1], state.running, state.health)
					frame := ansi.Strip(m.View())
					lines := strings.Split(frame, "\n")
					if len(lines) != size[1] {
						t.Fatalf("%s height=%d", section.Label, len(lines))
					}
					for _, line := range lines {
						if ansi.StringWidth(line) != size[0] {
							t.Fatalf("%s width=%d", section.Label, ansi.StringWidth(line))
						}
					}
					frames = append(frames, "=== "+section.Label+" ===\n"+frame)
				}
				teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(frames, "\n\n")))
			})
		}
	}
}

func serviceFooterMatchesBinding(m operatorModel, binding Binding, group string) bool {
	if m.serviceFooterUsesLabels() {
		if binding.Help == "C cancel" && group == "C cancel" {
			for _, key := range binding.Keys.Keys() {
				if key == "C" {
					return true
				}
			}
			return false
		}
		if binding.Help == "x clear settled" && group == "x clear settled" {
			for _, key := range binding.Keys.Keys() {
				if key == "x" {
					return true
				}
			}
			return false
		}
		for _, key := range binding.Keys.Keys() {
			lower := strings.ToLower(key)
			switch lower {
			case "s", "x", "r", "l", "d", "tab", "f5", "esc", "?":
				if serviceFooterLabel(lower, binding.Help) == group {
					return true
				}
			}
		}
		return false
	}
	return binding.Help == group
}

func (m operatorModel) serviceFooterUsesLabels() bool {
	return m.service != "" && m.navigationLevel() == 2
}

func assertServiceFooterKeysBoundAndEnabled(t *testing.T, m operatorModel, groups []string, help string) {
	t.Helper()
	scope := m.keyScope()
	bindings := m.bindings().ForScope(scope)
	checkBinding := func(binding Binding) {
		for _, key := range binding.Keys.Keys() {
			matched, ok := bindings.Match(scope, registryKey(key))
			if !ok {
				t.Fatalf("footer key %q is not bound in scope %+v", key, scope)
			}
			enabled, reason := matched.Enabled(m)
			if !enabled {
				t.Fatalf("footer key %q is disabled: %s", key, reason)
			}
		}
	}
	for _, group := range groups {
		matched := false
		for _, binding := range bindings {
			enabled, _ := binding.Enabled(m)
			if !enabled || !binding.Footer || binding.Help == "" || binding.Kind == Global {
				continue
			}
			if serviceFooterMatchesBinding(m, binding, group) {
				matched = true
				checkBinding(binding)
			}
		}
		if !matched {
			t.Fatalf("footer group %q is not backed by an enabled binding", group)
		}
	}
	if help != "" {
		matched := false
		for _, binding := range bindings {
			enabled, _ := binding.Enabled(m)
			if !enabled || !binding.Footer || binding.Kind != Global || !strings.HasPrefix(binding.Help, "?") {
				continue
			}
			matched = true
			checkBinding(binding)
		}
		if !matched {
			t.Fatalf("footer help %q is not backed by an enabled binding", help)
		}
	}
}

func assertServiceFooterContract(t *testing.T, m operatorModel) string {
	t.Helper()
	view := ansi.Strip(m.View())
	lines := strings.Split(view, "\n")
	if len(lines) != m.height {
		t.Fatalf("frame height %d, want %d", len(lines), m.height)
	}
	footer := lines[len(lines)-1]
	if want := m.serviceFooter(m.width); footer != want {
		t.Fatalf("footer is not the single-line service footer:\ngot  %q\nwant %q", footer, want)
	}
	if strings.Contains(footer, "Ctrl+C") {
		t.Fatalf("footer contains bare Ctrl+C: %q", footer)
	}
	groups, help := m.serviceFooterParts(m.width)
	assertServiceFooterKeysBoundAndEnabled(t, m, groups, help)
	return footer
}

func TestServiceFooterOneLinePerSectionAndL3Screen(t *testing.T) {
	now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		for _, state := range []struct {
			name, running, health string
		}{
			{"stopped", "no", "unknown"},
			{"running", "yes", "healthy"},
		} {
			for _, section := range operatorServiceSections {
				t.Run(fmt.Sprintf("L2/%dx%d/%s/%s", size[0], size[1], state.name, section.Label), func(t *testing.T) {
					t.Setenv("NO_COLOR", "1")
					m := serviceSectionGoldenFixture(t, section, size[0], size[1], state.running, state.health)
					footer := assertServiceFooterContract(t, m)
					switch state.running {
					case "no":
						if !strings.Contains(footer, "S start") || strings.Contains(footer, "X stop") || strings.Contains(footer, "R restart") {
							t.Fatalf("stopped footer mismatch: %q", footer)
						}
					case "yes":
						if !strings.Contains(footer, "X stop") || !strings.Contains(footer, "R restart") || strings.Contains(footer, "S start") {
							t.Fatalf("running footer mismatch: %q", footer)
						}
					}
				})
			}
		}
		for name, makeModel := range serviceScopedL3Fixtures(t, now) {
			t.Run(fmt.Sprintf("L3/%dx%d/%s", size[0], size[1], name), func(t *testing.T) {
				t.Setenv("NO_COLOR", "1")
				m := makeModel()
				m.width, m.height = size[0], size[1]
				if m.service == "" || m.navigationLevel() != 3 {
					t.Fatalf("fixture is not a service-scoped L3 screen: service=%q level=%d", m.service, m.navigationLevel())
				}
				assertServiceFooterContract(t, m)
			})
		}
	}
}

func serviceScopedL3Fixtures(t *testing.T, now time.Time) map[string]func() operatorModel {
	t.Helper()
	observed := func(m operatorModel) operatorModel {
		m.observationClock = func() time.Time { return now }
		m.setObservation(m.observationScope(), observationPoll{Observed: now, Displayed: now})
		return m
	}
	fixtures := map[string]func() operatorModel{}
	fixtures["config-editor"] = func() operatorModel {
		m := observed(configWorkspaceFixture(t))
		updated, _ := m.Update(registryKey("enter"))
		return updated.(operatorModel)
	}
	fixtures["config-preview"] = func() operatorModel {
		m := observed(configWorkspaceFixture(t))
		m.retainConfigOperations([]api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: []byte(`true`)}})
		m.draft = m.newConfigDraft()
		expires := "2099-12-15T02:00:00.000Z"
		id := "confirmation"
		phrase := "confirm config-patch " + strings.Repeat("a", 32)
		m.draft.Preview = &api.OperatorPreview{ActionID: "config_patch", PlanID: "plan", ServiceID: "root", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Availability: m.config.Availability, Targets: []string{"root"}, Effects: []string{"materialize_config"}, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
		return m
	}
	fixtures["config-diff"] = func() operatorModel {
		m := observed(configWorkspaceFixture(t))
		m.configTab = 1
		m.navigationSectionMode(operatorServiceSections[4])
		m.acceptPageSelection(m.ticket())
		diff := configHistoryDiffFixture()
		diff.ServiceID = m.service
		m.configHistory.Diff = &diff
		return m
	}
	fixtures["config-restore"] = func() operatorModel {
		m := observed(configWorkspaceFixture(t))
		m.configTab = 1
		m.navigationSectionMode(operatorServiceSections[4])
		m.acceptPageSelection(m.ticket())
		plan := configHistoryPlanFixture()
		m.configHistory.Restore = &operatorConfigRestore{Plan: &plan}
		return m
	}
	fixtures["logs-viewer"] = func() operatorModel {
		m := observed(logsFollowTestModel())
		m.enterLogViewer()
		return m
	}
	fixtures["logs-search"] = func() operatorModel {
		m := observed(logsFollowTestModel())
		m.enterLogViewer()
		updated, _ := m.Update(registryKey("/"))
		return updated.(operatorModel)
	}
	fixtures["log-source-search"] = func() operatorModel {
		m := observed(logsFollowTestModel())
		updated, _ := m.Update(registryKey("/"))
		return updated.(operatorModel)
	}
	fixtures["service-action-review"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.journey = "lifecycle"
		m.navigationTaskOpen = true
		m.serviceShortcutAction = "service_start"
		m.draft = operatorDraft{Dirty: true, Action: "service_start", Service: m.service}
		return m
	}
	fixtures["service-action-confirmation"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.journey = "lifecycle"
		m.navigationTaskOpen = true
		m.serviceShortcutAction = "service_start"
		phrase, id, expiry := "confirm service-start 0123456789abcdef0123456789abcdef", "confirmation", "2100-01-01T00:00:00.000Z"
		m.draft = operatorDraft{Dirty: true, Action: "service_start", Service: m.service, Preview: &api.OperatorPreview{PlanID: "plan", ServiceID: m.service, ActionID: "service_start", DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch", Targets: []string{m.service}, Effects: []string{"start_runtime"}, Availability: api.OperatorAvailability{Supported: true, Available: true}, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expiry}, ExpiresAt: expiry}}
		return m
	}
	fixtures["setup-review"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.journey = "setup"
		m.draft = operatorDraft{Dirty: true, Action: "setup_step_run", Service: m.service, SetupReview: true}
		return m
	}
	fixtures["metadata-edit"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.journey = "metadata"
		m.draft = operatorDraft{Dirty: true, Action: "service_meta_patch", Service: m.service, Selector: "favorite", Text: "true", Review: true}
		return m
	}
	fixtures["declared-review"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.declaredReadReview = true
		return m
	}
	fixtures["cancel-review"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.cancelReviewID = "operation"
		return m
	}
	fixtures["reload-pending"] = func() operatorModel {
		m := observed(serviceDetailsModel(120, 40))
		m.reloadShortcutPending = true
		m.loading = true
		return m
	}
	return fixtures
}

func TestServiceL2HeaderNeverActorUnknownOrMidWordTruncated(t *testing.T) {
	now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
	m := serviceDetailsModel(120, 40)
	m.connection = "default@127.0.0.1:3600"
	m.detail.Summary.Running = "yes"
	m.detail.Summary.HealthStatus = "healthy"
	m.observationClock = func() time.Time { return now }
	m.acceptPageSelection(m.ticket())
	m.setObservation(m.observationScope(), observationPoll{Observed: now, Displayed: now})
	m.serviceSecurity = operatorPageState[api.OperatorSecurityRow]{
		Snapshot: "security", Complete: true, Expiry: "2099-12-15T02:00:00.000Z",
		Rows: []api.OperatorSecurityRow{{Actor: &api.OperatorSecurityActor{ActorKind: "local-token"}}},
	}
	m.pageSelections["service_access"] = operatorPageSelection{Epoch: m.epoch, Service: m.service, Binding: m.binding}
	m.discovery = &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{ID: "read_inbox", Availability: api.OperatorAvailability{Supported: true, Available: true}}}}
	m.headerInbox = fleetSignalState{
		epoch: m.epoch, binding: m.binding, receipt: now,
		inbox: api.OperatorPage[api.OperatorInboxRow]{
			SnapshotID: "inbox", ExpiresAt: "2099-12-15T02:00:00.000Z",
			Rows: []api.OperatorInboxRow{
				{Visibility: "visible", Status: "unread"},
				{Visibility: "visible", Status: "unread"},
				{Visibility: "visible", Status: "unread"},
			},
		},
	}
	live := m.observationStatus(now)
	fields := []string{m.connection, live, "local-token", "inbox 3"}
	for _, width := range []int{20, 24, 30, 40, 50, 60, 80, 100, 120, 140} {
		header := ansi.Strip(m.serviceConnectionHeader(width))
		if ansi.StringWidth(header) != width {
			t.Fatalf("width %d: header width %d", width, ansi.StringWidth(header))
		}
		if strings.Contains(header, "actor:?") {
			t.Fatalf("width %d: header contains actor:?: %q", width, header)
		}
		if strings.Contains(header, "…") {
			t.Fatalf("width %d: header truncated with ellipsis: %q", width, header)
		}
		body := "Service Lasso"
		total := 4 + ansi.StringWidth(body)
		for _, field := range fields {
			if total+2+ansi.StringWidth(field) > width {
				break
			}
			body += "  " + field
			total += 2 + ansi.StringWidth(field)
		}
		want := ansi.Strip(" SL " + operatorRender(operatorBandStyle.Bold(true), padLine(body, width-4)))
		if header != want {
			t.Fatalf("width %d: header cut a field mid-word:\ngot  %q\nwant %q", width, header, want)
		}
	}
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		rendered := serviceDetailsModel(size[0], size[1])
		rendered.connection = "default@127.0.0.1:3600"
		rendered.detail.Summary.Running = "no"
		rendered.detail.Summary.HealthStatus = "unknown"
		rendered.observationClock = func() time.Time { return now }
		rendered.acceptPageSelection(rendered.ticket())
		rendered.setObservation(rendered.observationScope(), observationPoll{Observed: now, Displayed: now})
		header := ansi.Strip(strings.Split(rendered.View(), "\n")[0])
		if strings.Contains(header, "actor:?") {
			t.Fatalf("%dx%d L2 header leaks actor:?: %q", size[0], size[1], header)
		}
		if ansi.StringWidth(header) != size[0] {
			t.Fatalf("%dx%d header width %d", size[0], size[1], ansi.StringWidth(header))
		}
	}
}
