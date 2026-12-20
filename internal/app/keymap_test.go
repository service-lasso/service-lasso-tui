package app

import (
	"fmt"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func registryKey(name string) tea.KeyMsg {
	types := map[string]tea.KeyType{"enter": tea.KeyEnter, "esc": tea.KeyEsc, "left": tea.KeyLeft, "right": tea.KeyRight, "up": tea.KeyUp, "down": tea.KeyDown, "home": tea.KeyHome, "end": tea.KeyEnd, "pgup": tea.KeyPgUp, "pgdown": tea.KeyPgDown, "tab": tea.KeyTab, "shift+tab": tea.KeyShiftTab, "backspace": tea.KeyBackspace, "delete": tea.KeyDelete, "f2": tea.KeyF2, "f5": tea.KeyF5, "ctrl+s": tea.KeyCtrlS, "ctrl+r": tea.KeyCtrlR, "ctrl+k": tea.KeyCtrlK, "ctrl+c": tea.KeyCtrlC, "ctrl+u": tea.KeyCtrlU, "ctrl+v": tea.KeyCtrlV, "ctrl+f": tea.KeyCtrlF, "ctrl+h": tea.KeyCtrlH, "ctrl+j": tea.KeyCtrlJ, "ctrl+n": tea.KeyCtrlN, "ctrl+t": tea.KeyCtrlT, "ctrl+]": tea.KeyCtrlCloseBracket, " ": tea.KeySpace}
	if kind, ok := types[name]; ok {
		return tea.KeyMsg{Type: kind}
	}
	if strings.HasPrefix(name, "alt+") {
		msg := registryKey(strings.TrimPrefix(name, "alt+"))
		msg.Alt = true
		return msg
	}
	return tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(name)}
}

func registryFixtures(t *testing.T) map[string]operatorModel {
	fixtures := map[string]operatorModel{}
	for _, journey := range operatorViews {
		m := stackFixture()
		m.ctx = t.Context()
		m.journey = journey
		m.service = ""
		m.acceptPageSelection(m.ticket())
		fixtures["L1/"+journey] = m
		m.navigationParent = &operatorNavigationFrame{Journey: journey}
		fixtures["L2/item/"+journey] = m
	}
	for _, section := range operatorServiceSections {
		m := serviceDetailsModel(120, 36)
		m.ctx = t.Context()
		m.journey = section.Journey
		m.navigationSectionMode(section)
		m.acceptPageSelection(m.ticket())
		fixtures["L2/service/"+section.Label] = m
	}
	for _, task := range []string{"search", "catalog", "register", "restore", "diff", "pinned", "terminal", "terminal-input", "inspection", "cancel", "declared-review", "reload-pending", "retained", "editor", "setup-review", "help", "palette", "quit-review"} {
		m := configChrome249(t)
		m.width, m.height = 120, 1000
		switch task {
		case "search":
			m.logSearchDraft = &operatorDraft{}
		case "catalog":
			m.catalogInstall = &operatorCatalogInstall{Preview: &api.OperatorCatalogPreview{}}
		case "register":
			m.registerForm = &operatorRegisterForm{Field: 1}
		case "restore":
			plan := configHistoryPlanFixture()
			m.configHistory.Restore = &operatorConfigRestore{Plan: &plan}
		case "diff":
			diff := configHistoryDiffFixture()
			m.configHistory.Diff = &diff
		case "pinned":
			m.pinnedRelease = &operatorPinnedRelease{CandidateTag: "candidate"}
		case "terminal", "terminal-input":
			m.terminal = &operatorTerminalViewState{}
			m.terminal.inputEnabled = task == "terminal-input"
		case "inspection":
			m.navigationInspection = "observation"
		case "cancel":
			m.cancelReviewID = "operation"
		case "declared-review":
			m.declaredReadReview = true
		case "reload-pending":
			m.reloadShortcutPending = true
			m.loading = true
		case "retained":
			m.navigationTaskOpen = true
		case "editor":
			m.draft = operatorDraft{Dirty: true, Action: "config_patch"}
		case "setup-review":
			m.draft = operatorDraft{Dirty: true, Action: "setup_step_run", SetupReview: true}
		case "help":
			m.helpOpen = true
		case "palette":
			m.openPalette()
		case "quit-review":
			m.discardQuitReview = true
		}
		fixtures["L3/"+task] = m
	}
	filter := configWorkspaceFixture(t)
	filter.beginListFilter()
	fixtures["L3/list-filter"] = filter
	return fixtures
}

func TestBindingRegistry266PerScopeParity(t *testing.T) {
	for name, m := range registryFixtures(t) {
		t.Run(name, func(t *testing.T) {
			bindings := m.bindings().ForScope(m.keyScope())
			handled, help := map[string]bool{}, map[string]bool{}
			for _, group := range bindings.Grouped() {
				for _, binding := range group.Bindings {
					for _, candidate := range binding.Keys.Keys() {
						help[candidate] = true
					}
				}
			}
			for _, binding := range bindings {
				for _, candidate := range binding.Keys.Keys() {
					if handled[candidate] {
						t.Fatalf("duplicate %q", candidate)
					}
					handled[candidate] = true
					matched, ok := bindings.Match(m.keyScope(), registryKey(candidate))
					if !ok || matched.Run == nil {
						t.Fatalf("%q has no dispatch", candidate)
					}
					if matched.Help != binding.Help {
						t.Fatalf("%q resolves another binding", candidate)
					}
					enabled, reason := binding.Enabled(m)
					if !enabled && reason == "" {
						t.Fatalf("%q lacks reason", candidate)
					}
					if binding.Footer && enabled && !strings.Contains(bindings.Footer(m, binding.Kind == Global), binding.Help) {
						t.Fatalf("footer omitted %q", candidate)
					}
				}
			}
			if fmt.Sprint(handled) != fmt.Sprint(help) {
				t.Fatal("Help differs from handled keys")
			}
			for _, msg := range []tea.KeyMsg{{Type: tea.KeyRunes, Runes: []rune("ctrl+k")}, {Type: tea.KeyRunes, Runes: []rune{'q'}, Paste: true}} {
				if _, ok := bindings.Match(m.keyScope(), msg); ok {
					t.Fatal("text batch matched command")
				}
			}
		})
	}
}

func TestBindingRegistry266DisabledReasonsAndHelpScroll(t *testing.T) {
	m := configChrome249(t)
	m.config.Fields[0].Readonly = true
	m.width, m.height = 80, 24
	binding, ok := m.bindings().Match(m.keyScope(), registryKey("enter"))
	if !ok {
		t.Fatal("missing disabled edit binding")
	}
	if enabled, reason := binding.Enabled(m); enabled || reason == "" {
		t.Fatal("missing disabled reason")
	}
	updated, cmd := m.Update(registryKey("enter"))
	m = updated.(operatorModel)
	if cmd != nil || m.draft.Dirty {
		t.Fatal("disabled edit dispatched")
	}
	beforeRow, beforeScroll := m.row, m.scroll
	updated, _ = m.Update(registryKey("?"))
	m = updated.(operatorModel)
	found := false
	for i := 0; i < 100; i++ {
		if strings.Contains(m.operatorHelpView(), "unavailable") {
			found = true
			break
		}
		updated, _ = m.Update(registryKey("down"))
		m = updated.(operatorModel)
	}
	if !found {
		t.Fatal("disabled binding reason inaccessible in Help")
	}

	updated, _ = m.Update(registryKey("esc"))
	m = updated.(operatorModel)
	if m.helpOpen || m.row != beforeRow || m.scroll != beforeScroll {
		t.Fatal("Help changed owner selection")
	}
}

func TestBindingRegistry266PaletteHintsUseAdmittedScope(t *testing.T) {
	m := stackFixture()
	m.openPalette()
	if hint := m.paletteKeys(operatorPaletteItem{Journey: "fleet"}); hint != " [2]" {
		t.Fatalf("root hint %q", hint)
	}
	m.palette = nil
	m.service = "demo-api"
	m.journey = "logs"
	m.navigationParent = &operatorNavigationFrame{Journey: "overview"}
	if hint := m.paletteKeys(operatorPaletteItem{Journey: "config", Service: "demo-api"}); hint != " [c]" {
		t.Fatalf("section hint %q", hint)
	}
	if hint := m.paletteKeys(operatorPaletteItem{Journey: "config", Service: "other"}); hint != "" {
		t.Fatal("foreign item key hint")
	}
}

func updateRegistryKey(t *testing.T, m operatorModel, k string) operatorModel {
	t.Helper()
	next, cmd := m.Update(registryKey(k))
	if cmd != nil {
		t.Fatalf("%s unexpectedly requested I/O", k)
	}
	return next.(operatorModel)
}
func TestBindingRegistry266MultilinePayloadThroughUpdate(t *testing.T) {
	minimum, maximum := 0, 4096
	schema := &api.OperatorPayloadSchema{Types: []string{"string"}, Constraints: api.OperatorPayloadConstraints{MinLength: &minimum, MaxLength: &maximum}, Properties: []api.OperatorPayloadProperty{}, Required: []string{}}
	m := operatorModel{draft: operatorDraft{Action: "declared_action_run", Dirty: true, Payload: newOperatorPayloadNode(schema, true), InlinePayload: true}}
	m.showPayloadFocus()
	m.insertEditorText("line")
	for _, k := range []string{"ctrl+n", "ctrl+j", "ctrl+t"} {
		m = updateRegistryKey(t, m, k)
	}
	if m.draft.Text != "line\n\n\t" {
		t.Fatalf("control input lost: %q", m.draft.Text)
	}
	m.draft.ReferenceMode = true
	before := m.draft.Text
	m = updateRegistryKey(t, m, "ctrl+n")
	if m.draft.Text != before {
		t.Fatal("reference picker acquired text controls")
	}
}
func TestBindingRegistry266ConfigFieldAndNontextCatalogControls(t *testing.T) {
	ready := api.OperatorAvailability{Supported: true, Available: true}
	fields := []api.OperatorField{{Selector: "one", Type: "string", Value: []byte(`"first"`), Availability: ready}, {Selector: "two", Type: "string", Value: []byte(`"second"`), Availability: ready}}
	targets := []api.OperatorCatalogTarget{{TargetHandle: "one", SourceHandles: []string{"a", "b"}}, {TargetHandle: "two", SourceHandles: []string{"c", "d"}}}
	catalog := api.OperatorCatalog{Selector: "templates", Type: "template_entry", Availability: ready, Slots: []api.OperatorCatalogSlot{{Targets: targets}, {Targets: targets}}}
	m := operatorModel{journey: "config", service: "demo", config: &api.OperatorConfigForm{Fields: fields, Catalogs: []api.OperatorCatalog{catalog}}, draft: operatorDraft{Dirty: true, Action: "config_patch", Fields: fields[:1], Selector: "one", Text: "first", Values: map[string][]byte{}}}
	m = updateRegistryKey(t, m, "alt+f")
	if m.draft.Selector != "two" || m.draft.Text != "second" {
		t.Fatal("Alt+F lost field selection")
	}
	m = updateRegistryKey(t, m, "alt+k")
	if m.draft.Catalog == nil || m.taskTextFocused() {
		t.Fatal("Alt+K did not enter nontext template picker")
	}
	for _, check := range []struct {
		key   string
		value func(operatorModel) int
	}{{"alt+s", func(m operatorModel) int { return m.draft.SlotIndex }}, {"alt+t", func(m operatorModel) int { return m.draft.TargetIndex }}, {"alt+r", func(m operatorModel) int { return m.draft.SourceIndex }}} {
		m = updateRegistryKey(t, m, check.key)
		if check.value(m) != 1 {
			t.Fatalf("%s lost nontext collection control", check.key)
		}
	}
	m = updateRegistryKey(t, m, "alt+f")
	if m.draft.Catalog != nil || m.draft.Selector != "one" {
		t.Fatal("Alt+F failed to return from collection")
	}
}
func TestBindingRegistry266RootAndChoiceControlsThroughUpdate(t *testing.T) {
	m := operatorModel{draft: operatorDraft{Dirty: true, Action: "config_patch", Catalog: &api.OperatorCatalog{Type: "root_entry"}, RootMode: "read-only", RootProtected: true}}
	for _, k := range []string{"alt+w", "alt+h", "alt+b"} {
		m = updateRegistryKey(t, m, k)
	}
	if m.draft.RootMode != "read-write" || !m.draft.RootHidden || m.draft.RootProtected {
		t.Fatal("root control lost")
	}
	node := newOperatorPayloadNode(&api.OperatorPayloadSchema{Types: []string{"boolean"}, Properties: []api.OperatorPayloadProperty{}, Required: []string{}}, true)
	m = operatorModel{draft: operatorDraft{Dirty: true, Action: "declared_action_run", Payload: node}}
	m.showPayloadFocus()
	m = updateRegistryKey(t, m, "alt+n")
	if node.Text != "true" {
		t.Fatal("nontext boolean choice lost")
	}
	for _, binding := range m.bindings() {
		for _, candidate := range binding.Keys.Keys() {
			if candidate == "alt+w" || candidate == "alt+f" {
				t.Fatal("unrelated config controls leaked into boolean scope")
			}
		}
	}
}

func TestBindingRegistry266HelpFiniteReverseScroll(t *testing.T) {
	m := configChrome249(t)
	m.width, m.height = 80, 24
	m = updateRegistryKey(t, m, "?")
	if count := strings.Count(m.View(), "Esc / ? Close help"); count != 1 || strings.Contains(m.View(), "? Help") {
		t.Fatal("Help close shortcut is duplicated or stale")
	}
	for _, reverse := range []string{"up", "pgup"} {
		m = updateRegistryKey(t, m, "end")
		bottom := m.View()
		last := m.helpOffset
		if last != m.helpMaxOffset() || last <= 0 {
			t.Fatal("End did not store finite last offset")
		}
		m = updateRegistryKey(t, m, reverse)
		if m.helpOffset >= last || m.View() == bottom {
			t.Fatalf("%s could not reverse End", reverse)
		}
	}
	for i := 0; i < 100; i++ {
		m = updateRegistryKey(t, m, "pgdown")
	}
	if m.helpOffset != m.helpMaxOffset() {
		t.Fatal("overscroll escaped finite budget")
	}
	bottom := m.View()
	m = updateRegistryKey(t, m, "up")
	if m.View() == bottom || m.helpOffset >= m.helpMaxOffset() {
		t.Fatal("reverse overscroll stayed at bottom")
	}
}

func TestBindingRegistry266FocusedConfigKeepsQuitAction(t *testing.T) {
	m := configChrome249(t)
	m.width, m.height = 80, 24
	m = updateRegistryKey(t, m, "enter")
	if !m.taskTextFocused() {
		t.Fatal("fixture did not focus Config editor")
	}
	if strings.Contains(m.View(), "Ctrl+C") || m.operatorGlobalHints() != "Ctrl+C Quit" {
		t.Fatal("focused service footer leaked bare quit or lost global quit action")
	}
	binding, ok := m.bindings().Match(m.keyScope(), registryKey("ctrl+c"))
	if !ok || binding.Help != "Ctrl+C Quit" {
		t.Fatal("focused label differs from dispatch")
	}
	_, cmd := m.Update(registryKey("ctrl+c"))
	if cmd == nil {
		t.Fatal("focused Ctrl+C did not quit")
	}
	if _, ok := cmd().(tea.QuitMsg); !ok {
		t.Fatal("focused Ctrl+C dispatched something else")
	}
	broad := stackFixture()
	if broad.operatorGlobalHints() != operatorGlobalFooter {
		t.Fatal("broad footer changed")
	}
}
