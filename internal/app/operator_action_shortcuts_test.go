package app

import (
	"context"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestAction269ServiceShortcutsDescendAdjacentAndRestore(t *testing.T) {
	for _, actionKey := range []string{"S", "X", "R", "L", "D"} {
		for _, source := range []string{"overview", "logs", "config", "detail"} {
			t.Run(actionKey+source, func(t *testing.T) {
				m := stackFixture()
				m.ctx = context.Background()
				m.journey = source
				if source == "overview" {
					m.service = ""
				} else {
					m.service = "demo-api"
				}
				m.row, m.scroll = 1, 0
				m.acceptPageSelection(m.ticket())
				old := m
				next, _ := shortcutKey(m, actionKey)
				m = next
				expectedLevel := 3
				if source == "overview" {
					expectedLevel = 2
				}
				if m.navigationLevel() != expectedLevel || m.serviceShortcutAction != serviceActionForKey(actionKey) || m.draft.Dirty {
					t.Fatal("shortcut changed scope or drafted before availability")
				}
				if source == "overview" {
					m.loading = false
					m.acceptPageSelection(m.ticket())
					m.lifecycle = pointerLifecycle269()
					m.selectServiceShortcut()
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
					if m.navigationLevel() != 3 {
						t.Fatal("Enter skipped guarded task")
					}
				}
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
				if m.navigationLevel() != 2 || m.draft.Dirty {
					t.Fatal("Esc did not leave guarded task")
				}
				if source != "overview" && (m.journey != old.journey || m.row != old.row || m.scroll != old.scroll) {
					t.Fatal("Esc lost originating section or selection")
				}
				if source == "overview" {
					m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
					if m.navigationLevel() != 1 || m.row != old.row {
						t.Fatal("second Esc lost Stack row")
					}
				}
			})
		}
	}
}
func pointerLifecycle269() *api.OperatorLifecycleAvailability {
	value := operatorReloadLifecycleFixture()
	return &value
}

func TestAction269SectionsAreScopedAndBackupsDistinct(t *testing.T) {
	for _, section := range operatorServiceSections {
		m := stackFixture()
		m.ctx = context.Background()
		m.journey = "detail"
		m.service = "demo-api"
		m.acceptPageSelection(m.ticket())
		m, _ = shortcutKey(m, section.Key)
		if m.navigationLevel() != 2 || m.journey != section.Journey || !m.navigationSectionCurrent(section) {
			t.Fatalf("wrong section %s: %s tab%d", section.Key, m.journey, m.configTab)
		}
	}
	m := stackFixture()
	m.service = ""
	m.ctx = context.Background()
	m.acceptPageSelection(m.ticket())
	before := m.request
	m, _ = shortcutKey(m, "r")
	if m.request != before {
		t.Fatal("legacy r refreshed L1")
	}
}
func TestAction269FleetRestartRequiresReadbackAndStopsOnEscape(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.fleet = fleetAppFixture(true, false)
	m.acceptPageSelection(m.ticket())
	m, _ = shortcutKey(m, "W")
	if m.fleetRestart == nil || m.navigationLevel() != 2 || m.fleetShortcutAction != api.OperatorStopAll || !strings.Contains(m.navigationItem, "Restart all") {
		t.Fatal("W did not select adjacent Stop-all stage")
	}
	op, _, _ := terminalRefreshFixture(t)
	op.ActionID = api.OperatorStopAll
	op.Scope = api.OperatorRuntimeScope
	op.ServiceID = ""
	op.Status = "succeeded"
	m.operation = &api.OperatorReadback{Operation: op}
	sequence := *m.fleetRestart
	sequence.StopID = op.OperationID
	m.fleetRestart = &sequence
	m.loading = false
	if m.fleetRestartReady() || m.advanceFleetRestart() != nil {
		t.Fatal("submission substituted for durable readback")
	}
	sequence.Readback = true
	m.fleetRestart = &sequence
	if !m.fleetRestartReady() {
		t.Fatal("successful readback not eligible for independent next preview")
	}
	m.navigationTaskOpen = true
	earlier := m
	next, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if command != nil || m.fleetRestart != nil || m.operation == nil || m.operation.Operation.OperationID != op.OperationID || m.advanceFleetRestart() != nil {
		t.Fatal("Esc lost Stop result or left executable restart intent")
	}
	if earlier.fleetRestart == nil || earlier.fleetRestart.AwaitingStart {
		t.Fatal("later reducer mutated earlier restart model")
	}
}
func TestAction269KeysNoticePersistsOnlyPresentation(t *testing.T) {
	directory := t.TempDir()
	path := filepath.Join(directory, "tui-preferences.json")
	if err := os.WriteFile(path, []byte(`{"theme":"light"}`), 0600); err != nil {
		t.Fatal(err)
	}
	m := operatorModel{keysNotice: true, keysNoticePath: path}
	m.acknowledgeKeysNotice()
	bytes, err := os.ReadFile(path)
	if err != nil || !strings.Contains(string(bytes), `"keysRevision": 2`) || !strings.Contains(string(bytes), `"theme": "light"`) || m.keysNotice {
		t.Fatal("notice did not preserve metadata")
	}
	info, _ := os.Stat(path)
	if runtime.GOOS != "windows" && info.Mode().Perm()&0077 != 0 {
		t.Fatal("presentation metadata is not private")
	}
}
func TestAction269DeclaresExactScopeAndLiteralTaskKeys(t *testing.T) {
	for _, source := range []string{"overview", "logs", "config", "inbox", "security"} {
		m := stackFixture()
		m.journey = source
		m.acceptPageSelection(m.ticket())
		if source == "overview" || source == "inbox" || source == "security" {
			m.service = ""
			m.acceptPageSelection(m.ticket())
		}
		for _, key := range []string{"S", "X", "R", "L", "D"} {
			binding, ok := m.bindings().Match(m.keyScope(), registryKey(key))
			want := source == "overview" || source == "logs" || source == "config"
			if ok != want {
				t.Fatalf("%s bound in %s =%v", key, source, ok)
			}
			if ok && binding.Kind != Action {
				t.Fatalf("%s mislabeled as a non-action", key)
			}
		}
	}
	m := configChrome249(t)
	m.ctx = context.Background()
	m.beginEdit()
	for _, text := range []string{"S", "X", "R", "L", "D", "q", "?", ":"} {
		before := m.draft.Text
		m, _ = shortcutKey(m, text)
		if m.draft.Text != before+text {
			t.Fatal("shortcut escaped focused editor")
		}
	}

}

func TestAction269KeysNoticeAcceptsNullPreferences(t *testing.T) {
	path := filepath.Join(t.TempDir(), "prefs.json")
	if err := os.WriteFile(path, []byte("null"), 0600); err != nil {
		t.Fatal(err)
	}
	if err := persistKeysRevision(path); err != nil {
		t.Fatal(err)
	}
}

func TestAction269FleetRestartLoadsFreshStartAfterDurableStop(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.acceptPageSelection(m.ticket())
	operation, _, _ := terminalRefreshFixture(t)
	operation.ActionID = api.OperatorStopAll
	operation.Scope = api.OperatorRuntimeScope
	operation.ServiceID = ""
	m.operation = &api.OperatorReadback{Operation: operation}
	m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding, StopID: operation.OperationID, Readback: true}
	m.navigationTaskOpen = true
	m.draft.Sent = true
	raw, err := savedV3Bytes(api.OperatorSavedV3{Version: 3, OperationID: operation.OperationID, Scope: api.OperatorRuntimeScope, ActionID: api.OperatorStopAll, Context: m.binding})
	if err != nil {
		t.Fatal(err)
	}
	directory, err := filepath.EvalSymlinks(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(directory, "operation.json")
	if err = os.WriteFile(path, raw, 0600); err != nil {
		t.Fatal(err)
	}
	m.store = fileOperationStore{path: path}
	m.saved = raw
	sequence := m.fleetRestart
	command := m.advanceFleetRestart()
	if command == nil || m.operation != nil || m.fleetRestart == nil || !m.fleetRestart.AwaitingStart || sequence.AwaitingStart || m.draft.Sent {
		t.Fatalf("Stop readback did not produce a fresh independently guarded Start stage: %s", m.custodyWarning)
	}
	nextFleet := fleetAppFixture(true, false)
	nextFleet.RuntimeRevision = "fresh-start-revision"
	for i := range nextFleet.MutationBindings {
		if nextFleet.MutationBindings[i].ActionID == api.OperatorStartAll {
			nextFleet.MutationBindings[i].ExpectedRevision = &nextFleet.RuntimeRevision
		}
	}
	updated, preview := m.Update(operatorLoaded{Ticket: m.ticket(), Data: *nextFleet})
	m = updated.(operatorModel)
	if preview == nil || !m.draft.Dirty || m.draft.Action != api.OperatorStartAll || m.draft.Expected != "fresh-start-revision" || m.draft.Preview != nil || m.draft.Sent {
		t.Fatal("second stage borrowed old preview or skipped fresh Start preview")
	}
	m.draft.Text = "old stop phrase"
	if m.submitPreview() != nil {
		t.Fatal("old phrase authorized the new stage")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.fleetRestart != nil || !strings.Contains(m.warning, "Stop all succeeded") {
		t.Fatal("decline lost Stop-only outcome or retained Start sequence")
	}
	if m.cancel != nil {
		m.cancel()
	}
}

func TestAction269ShortcutBreadcrumbUsesActionsSection(t *testing.T) {
	for _, source := range []string{"overview", "logs"} {
		m := stackFixture()
		m.ctx = context.Background()
		m.journey = source
		if source == "overview" {
			m.service = ""
		}
		m.acceptPageSelection(m.ticket())
		m, _ = shortcutKey(m, "S")
		if source == "overview" {
			m.loading = false
			m.lifecycle = pointerLifecycle269()
			m.acceptPageSelection(m.ticket())
			m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
		}
		if !strings.Contains(m.navigationBreadcrumb(), " > Actions > Start service") || strings.Contains(m.navigationBreadcrumb(), "Lifecycle") {
			t.Fatal(m.navigationBreadcrumb())
		}
	}
}

func TestAction269FleetRestartEscapeAfterStartKeepsDurableOwner(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.navigationTaskOpen = true
	m.acceptPageSelection(m.ticket())
	operation, _, _ := terminalRefreshFixture(t)
	operation.Scope = api.OperatorRuntimeScope
	operation.ServiceID = ""
	operation.ActionID = api.OperatorStartAll
	running := operation
	running.Status = "running"
	running.Phase = "executing"
	running.Outcome = nil
	m.operation = &api.OperatorReadback{Operation: running}
	m.saved = []byte("original record")
	m.draft = operatorDraft{Sent: true, Scope: api.OperatorRuntimeScope, Action: api.OperatorStartAll}
	m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding, StopID: "stop", StartID: operation.OperationID, Readback: true, AwaitingStart: true, StopSucceeded: true}
	next, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if command != nil || m.fleetRestart == nil || m.operation.Operation.Status != "running" || strings.Contains(m.warning, "cancelled") || string(m.saved) != "original record" {
		t.Fatal("Escape retired dispatched Start or falsely reported cancellation")
	}
	m.pollInFlight = true
	m.pollRequest = 1
	next, _ = m.Update(operatorPoll{Epoch: m.epoch, Sequence: 1, ID: operation.OperationID, Binding: m.binding, Readback: api.OperatorReadback{Operation: operation}})
	m = next.(operatorModel)
	if m.fleetRestart != nil || !strings.Contains(m.warning, "Stop all and Start all succeeded") || m.operation.Operation.Status != "succeeded" || string(m.saved) != "original record" {
		t.Fatal("hidden dispatched Start did not settle its original durable result")
	}
}

func TestAction269FleetRestartEscapeBeforeStartIDRetainsDispatch(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.navigationTaskOpen = true
	m.acceptPageSelection(m.ticket())
	m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding, StopID: "stop", Readback: true, AwaitingStart: true, StopSucceeded: true}
	ticket := m.ticket()
	m.draft = operatorDraft{Sent: true, Scope: api.OperatorRuntimeScope, Action: api.OperatorStartAll, Context: m.binding, MutationTicket: &ticket}
	next, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if command != nil || m.fleetRestart == nil || m.fleetRestart.StartID != "" || !m.draft.Sent || m.draft.MutationTicket == nil || strings.Contains(m.warning, "cancelled") {
		t.Fatal("Escape erased pending second-stage execute custody")
	}
	if m.openFleetShortcut(api.OperatorStartAll) != nil || m.fleetRestart == nil {
		t.Fatal("new shortcut replaced pending Start dispatch")
	}
}

func TestAction269StackCancellationDescendsThroughSelectedItem(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.service = ""
	m.row = 1
	m.acceptPageSelection(m.ticket())
	operation, _, _ := terminalRefreshFixture(t)
	operation.Status = "running"
	operation.Phase = "executing"
	operation.Outcome = nil
	operation.CancellationSupported = true
	m.operation = &api.OperatorReadback{Operation: operation}
	m, _ = shortcutKey(m, "C")
	if m.navigationLevel() != 2 || m.cancelShortcutID != operation.OperationID || m.cancelReviewID != "" || m.navigationParent == nil || m.navigationParent.Row != 1 {
		t.Fatal("Stack cancellation skipped adjacent selected item")
	}
	m.loading = false
	m.acceptPageSelection(m.ticket())
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationLevel() != 3 || m.cancelReviewID != operation.OperationID || m.cancelAttempted {
		t.Fatal("Enter did not select exact guarded cancellation review")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 1 || m.row != 1 || m.cancelAttempted || m.operation.Operation.OperationID != operation.OperationID {
		t.Fatal("declined cancel lost original operation or Stack row")
	}
}

func TestAction269AcceptedOperationReplacesConfirmationModal(t *testing.T) {
	for _, action := range []string{"service_start", api.OperatorStartAll} {
		for _, width := range []int{80, 120} {
			m := stackFixture()
			m.width, m.height = width, 24
			m.navigationTaskOpen = true
			operation, _, _ := terminalRefreshFixture(t)
			operation.OperationID = "mcp-operation-" + strings.Repeat("a", 36)
			operation.ActionID = action
			if action == api.OperatorStartAll {
				m.journey, m.service = "fleet", ""
				operation.Scope = api.OperatorRuntimeScope
				operation.ServiceID = ""
				m.fleetShortcutAction = action
			} else {
				m.journey = "lifecycle"
				m.serviceShortcutAction = action
			}
			m.operation = &api.OperatorReadback{Operation: operation}
			m.draft = operatorDraft{}
			view := m.View()
			if m.usesActionModal() || !strings.Contains(view, action+" succeeded/completed") || strings.Contains(view, "Core has not admitted an executable preview") {
				t.Fatalf("admitted %s readback hidden at %d", action, width)
			}
		}
	}
}

func TestAction269FleetRestartLoadingKeepsItsModal(t *testing.T) {
	m := stackFixture()
	m.journey, m.service = "fleet", ""
	m.navigationTaskOpen = true
	m.loading = true
	m.fleetShortcutAction = api.OperatorStartAll
	m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding, StopID: "stop", Readback: true, StopSucceeded: true, AwaitingStart: true}
	if !m.usesActionModal() || !strings.Contains(m.View(), "Reading Core availability and preview") {
		t.Fatal("second-stage availability lost the modal owner")
	}
}

func TestAction269CompactReadbackPinsStatusBesideCustodyWarnings(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 80, 24
	m.journey = "lifecycle"
	m.navigationTaskOpen = true
	m.serviceShortcutAction = "service_start"
	m.acceptPageSelection(m.ticket())
	operation, _, _ := terminalRefreshFixture(t)
	operation.OperationID = "mcp-operation-" + strings.Repeat("a", 36)
	m.operation = &api.OperatorReadback{Operation: operation}
	m.lifecycle = pointerLifecycle269()
	m.custodyWarning = "Owned storage warning retained"
	m.terminalRefreshWarning = "Original service unavailable"
	m.warning = "Owned request warning retained"
	m.errorText = "Owned current read unavailable"
	for i := 0; i < 12; i++ {
		m.fieldErrors = append(m.fieldErrors, api.OperatorFieldError{Selector: "owned-field", Code: "invalid_request"})
	}
	view := m.View()
	for _, part := range []string{operation.OperationID, "service_start succeeded/completed", "Storage custody:", "Owned storage warning retained", "Original service refresh failed:"} {
		if !strings.Contains(view, part) {
			t.Fatalf("compact result lost %q\n%s", part, view)
		}
	}
}

func TestAction269KeysNoticeInitializesAtOperatorEntryAndIgnoresUnknownInput(t *testing.T) {
	directory := t.TempDir()
	t.Setenv("HOME", directory)
	t.Setenv("XDG_CONFIG_HOME", directory)
	t.Setenv("APPDATA", directory)
	m := NewOperator(nil, context.Background(), "owned").(operatorModel)
	if !m.keysNotice || m.keysNoticePath == "" {
		t.Fatal("ordinary constructor missed the first-use notice")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyNull})
	if !m.keysNotice {
		t.Fatal("unhandled terminal response acknowledged the notice")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRight})
	if m.keysNotice {
		t.Fatal("handled navigation did not acknowledge the notice")
	}
	if _, err := os.Stat(m.keysNoticePath); err != nil {
		t.Fatal("presentation acknowledgement was not persisted")
	}
	again := NewOperator(nil, context.Background(), "owned").(operatorModel)
	if again.keysNotice {
		t.Fatal("acknowledged notice appeared again")
	}
}
