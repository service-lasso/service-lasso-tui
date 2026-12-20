package app

import (
	"context"
	"encoding/json"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func shortcutKey(m operatorModel, key string) (operatorModel, tea.Cmd) {
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)})
	return next.(operatorModel), cmd
}
func TestFleetShortcutsDescendOneLevelAndRestoreRow(t *testing.T) {
	for _, key := range []string{"A", "Z"} {
		t.Run(key, func(t *testing.T) {
			m := dashboardTestModel()
			m.ctx = context.Background()
			m.journey, m.service, m.row = "fleet", "", 1
			m.fleet = fleetAppFixture(true, false)
			m.acceptPageSelection(m.ticket())
			next, cmd := shortcutKey(m, key)
			want := 0
			if key == "Z" {
				want = 1
			}
			if cmd != nil || next.navigationLevel() != 2 || next.row != want || next.draft.Dirty || next.navigationParent == nil || next.navigationParent.Row != 1 {
				t.Fatal("fleet shortcut skipped adjacent action review or lost origin")
			}
			escaped, _ := next.Update(tea.KeyMsg{Type: tea.KeyEsc})
			back := escaped.(operatorModel)
			if back.navigationLevel() != 1 || back.row != 1 {
				t.Fatal("Fleet Escape failed to restore original row")
			}
		})
	}
}
func TestGuardedShortcutScopesAndStaleSelection(t *testing.T) {
	for _, journey := range []string{"logs", "inbox", "security"} {
		for _, key := range []string{"A", "Z", "L"} {
			m := dashboardTestModel()
			m.ctx = context.Background()
			m.journey, m.service = journey, ""
			m.acceptPageSelection(m.ticket())
			next, cmd := shortcutKey(m, key)
			if cmd != nil || next.draft.Dirty || next.pendingLifecycleAction != "" || next.navigationParent != nil {
				t.Fatalf("%s leaked into %s", key, journey)
			}
		}
	}
	for _, key := range []string{"A", "Z", "L"} {
		m := dashboardTestModel()
		m.ctx = context.Background()
		m.journey = "logs"
		if key != "L" {
			m.journey, m.service = "fleet", ""
			m.fleet = fleetAppFixture(true, false)
		}
		next, cmd := shortcutKey(m, key)
		if cmd != nil || next.pendingLifecycleAction != "" || next.navigationParent != nil {
			t.Fatal("stale selection acquired shortcut authority")
		}
	}
}
func TestReloadShortcutEverySectionAndPendingEscape(t *testing.T) {
	for _, section := range operatorServiceSections {
		t.Run(section.Label, func(t *testing.T) {
			m := dashboardTestModel()
			m.ctx = context.Background()
			m.ctx = context.Background()
			m.journey = section.Journey
			m.navigationSectionMode(section)
			m.row, m.scroll = 3, 2
			m.acceptPageSelection(m.ticket())
			next, _ := shortcutKey(m, "L")
			if next.navigationLevel() != 3 || !strings.Contains(next.navigationBreadcrumb(), "L3") || next.navigationTabs() != "" {
				t.Fatal("pending Reload is not an explicit L3 task")
			}
			if next.journey != "lifecycle" || next.pendingLifecycleAction != "service_reload" || next.reloadShortcutOrigin == nil {
				t.Fatal("L did not enter guarded Reload availability route")
			}
			ticket := next.ticket()
			escaped, _ := next.Update(tea.KeyMsg{Type: tea.KeyEsc})
			back := escaped.(operatorModel)
			if back.navigationLevel() != 2 || back.journey != m.journey || back.row != 3 || back.scroll != 2 || back.detailTab != m.detailTab || back.pendingLifecycleAction != "" {
				t.Fatal("pending Reload Escape lost original section/row")
			}
			late, _ := back.Update(operatorLoaded{Ticket: ticket, Data: operatorReloadLifecycleFixture()})
			if late.(operatorModel).draft.Dirty {
				t.Fatal("late availability reopened cancelled task")
			}
		})
	}
}
func TestFleetShortcutUnavailableCannotDraft(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.fleet = fleetAppFixture(true, false)
	m.fleet.MutationBindings[1].Availability.Available = false
	m.acceptPageSelection(m.ticket())
	next, _ := shortcutKey(m, "Z")
	next, _ = shortcutKey(next, "enter")
	if next.draft.Dirty {
		t.Fatal("unavailable stop-all drafted")
	}
}

// Real HTTP fixture isolates shortcut dispatch from the pre-existing client guard.
func TestShortcutConfirmationDispatchesExactlyOnce(t *testing.T) {
	for _, action := range []string{"service_start", "service_stop", "service_restart", "service_reload", api.OperatorStartAll, api.OperatorStopAll} {
		t.Run(action, func(t *testing.T) {
			for _, outcome := range []string{"decline", "wrong", "exact", "actor", "revision", "selection"} {
				t.Run(outcome, func(t *testing.T) {
					m := dashboardTestModel()
					m.ctx = context.Background()
					m.journey = "logs"
					m.acceptPageSelection(m.ticket())
					ready := api.OperatorAvailability{Supported: true, Available: true}
					expires := "2099-10-08T00:00:00.000Z"
					id := "confirmation"
					phrase := "confirm " + strings.ReplaceAll(action, "_", "-") + " " + strings.Repeat("a", 32)
					preview := api.OperatorPreview{PlanID: "plan", ServiceID: "demo-api", ActionID: action, DefinitionRevision: "definition", ExpectedRevision: "revision", Generation: "generation", ModelEpoch: "epoch", Targets: []string{"demo-api"}, Effects: []string{"reload_runtime"}, Availability: ready, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
					lifecycle := operatorReloadLifecycleFixture()
					fleet := fleetAppFixture(false, false)
					if api.OperatorFleetAction(action) {
						m.journey, m.service = "fleet", ""
						m.fleet = fleet
						preview.Scope = api.OperatorRuntimeScope
						preview.ServiceID, preview.DefinitionRevision = "", ""
						preview.ExpectedRevision = "runtime-fresh"
						preview.Effects = []string{"start_runtime"}
						if action == api.OperatorStopAll {
							preview.Effects = []string{"stop_runtime"}
						}
						for _, binding := range fleet.MutationBindings {
							fleet.Capabilities = append(fleet.Capabilities, api.OperatorCapability{ID: binding.ActionID, Availability: ready, RequiredProfile: "administrator", RequiredScopes: []string{"service-lasso:read", "service-lasso:runtime:admin"}, ConfirmationPolicy: "required", BindingRequirements: []string{"runtime_generation"}})
						}
						m.acceptPageSelection(m.ticket())
					}
					executes := 0
					afterPreview := false
					server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
						write := func(data any) {
							json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: data})
						}
						switch {
						case strings.HasSuffix(r.URL.Path, "reconciliation-context"):
							binding := m.binding
							if afterPreview && outcome == "actor" {
								binding = selectedOperatorTestContext("b")
							}
							json.NewEncoder(w).Encode(struct {
								ContractVersion string              `json:"contractVersion"`
								Context         api.OperatorContext `json:"context"`
							}{"service-lasso-durable-reconciliation-context.v1", binding})
						case strings.HasSuffix(r.URL.Path, "/lifecycle-availability"):
							current := lifecycle
							if afterPreview && outcome == "revision" {
								revision := "changed"
								for i := range current.MutationBindings {
									if current.MutationBindings[i].ActionID == action {
										current.MutationBindings[i].ExpectedRevision = &revision
									}
								}
							}
							write(current)
						case strings.HasSuffix(r.URL.Path, "/runtime/availability"):
							current := *fleet
							if afterPreview && outcome == "revision" {
								current.RuntimeRevision = "changed"
							}
							write(current)
						case strings.HasSuffix(r.URL.Path, "/preview"):
							write(preview)
						case r.Method == "POST":
							executes++
							w.WriteHeader(503)
						default:
							t.Errorf("unexpected request %s", r.URL.Path)
							w.WriteHeader(404)
						}
					}))
					defer server.Close()
					client, err := api.NewClient(server.URL, server.Client(), "fixture-token")
					if err != nil {
						t.Fatal(err)
					}
					m.client = client
					if !api.OperatorFleetAction(action) {
						actionKey := map[string]string{"service_start": "S", "service_stop": "X", "service_restart": "R", "service_reload": "L"}[action]
						m, _ = shortcutKey(m, actionKey)
						loaded, previewCommand := m.Update(operatorLoaded{Ticket: m.ticket(), Data: lifecycle})
						m = loaded.(operatorModel)
						if previewCommand == nil {
							t.Fatal("Reload availability failed to open guarded preview")
						}
						reply := previewCommand().(operatorPreviewed)
						if reply.Err != nil {
							t.Fatal(reply.Err)
						}
						loaded, _ = m.Update(reply)
						m = loaded.(operatorModel)
					} else {
						key := "A"
						if action == api.OperatorStopAll {
							key = "Z"
						}
						m, _ = shortcutKey(m, key)
						entered, previewCommand := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
						m = entered.(operatorModel)
						if previewCommand == nil {
							t.Fatal("Fleet Enter failed to open guarded preview")
						}
						reply := previewCommand().(operatorPreviewed)
						if reply.Err != nil {
							t.Fatal(reply.Err)
						}
						entered, _ = m.Update(reply)
						m = entered.(operatorModel)
					}
					if !m.draft.Dirty || m.draft.Action != action {
						t.Fatalf("shortcut failed to stage %s", action)
					}
					if m.draft.Preview == nil {
						t.Fatal("admitted preview was not retained")
					}
					afterPreview = true
					m.loading = false
					m.navigationTaskOpen = true
					if outcome == "decline" {
						next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
						m = next.(operatorModel)
						if m.draft.Dirty || cmd != nil && m.reloadShortcutOrigin != nil {
							t.Fatal("decline retained executable task")
						}
						if executes != 0 {
							t.Fatal("decline executed")
						}
						return
					}
					text := phrase
					if outcome == "wrong" {
						text = "wrong"
					}
					m.draft.Text = text
					if outcome == "selection" {
						m.selection++
					}
					next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
					m = next.(operatorModel)
					if outcome == "wrong" || outcome == "selection" {
						if cmd != nil || executes != 0 {
							t.Fatal("invalid confirmation dispatched")
						}
						return
					}
					if cmd == nil {
						t.Fatal("exact phrase did not dispatch guarded command")
					}
					reply := cmd().(operatorSubmitted)
					want := 1
					if outcome == "actor" || outcome == "revision" {
						want = 0
					}
					if executes != want {
						t.Fatalf("execute count %d want %d; error %v", executes, want, reply.Err)
					}
					if m.submitPreview() != nil {
						t.Fatal("sent confirmation replayed")
					}
				})
			}
		})
	}
}

func TestReloadEscapeRestoresConfigBackupsAndSelection(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.journey = "config"
	m.configTab = 1
	m.configHistory.Loaded = true
	m.configHistory.Revisions = configHistoryBackupsFixture(true).Revisions
	m.row = m.configHistoryBackupOffset() + 1
	m.scroll = 1
	m.acceptPageSelection(m.ticket())
	row := m.row
	m, _ = shortcutKey(m, "L")
	escaped, command := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = escaped.(operatorModel)
	if command == nil || m.journey != "config" || m.configTab != 1 || m.row != row || m.scroll != 1 {
		t.Fatal("Reload Escape lost Config Backups selection or refresh")
	}
	restored, _ := m.Update(operatorConfigReloaded{Ticket: m.ticket(), Form: configHistoryFormFixture(), Backups: configHistoryBackupsFixture(true), Drift: configHistoryDriftFixture()})
	m = restored.(operatorModel)
	if !m.configHistory.Loaded || len(m.configHistory.Revisions) != 2 || m.row != row || m.configTab != 1 {
		t.Fatal("Config Backups read did not restore original selected backup")
	}
}

func TestShortcutFooterAndHelpAt80Columns(t *testing.T) {
	m := dashboardTestModel()
	m.width, m.height = 80, 24
	m.journey, m.service = "fleet", ""
	m.fleet = fleetAppFixture(true, false)
	m.acceptPageSelection(m.ticket())
	for _, label := range []string{"A Start all", "Z Stop all"} {
		if !strings.Contains(m.View(), label) {
			t.Fatalf("Fleet footer lost %s", label)
		}
	}
	m.helpOpen = true
	if !strings.Contains(m.View(), "A Start all") || !strings.Contains(m.View(), "Z Stop all") {
		t.Fatal("Fleet L1 help lost shortcut labels")
	}
	m.navigationParent = &operatorNavigationFrame{Journey: "fleet"}
	if strings.Contains(m.View(), "A Start all") || strings.Contains(m.View(), "Z Stop all") {
		t.Fatal("Fleet L2 Help advertises L1 shortcuts")
	}
	for _, section := range operatorServiceSections {
		m.journey, m.service = section.Journey, "demo-api"
		m.navigationSectionMode(section)
		m.acceptPageSelection(m.ticket())
		m.helpOpen = false
		if !strings.Contains(m.View(), "L reload") {
			t.Fatalf("service footer cropped Reload in %s", section.Label)
		}
		m.helpOpen = true
		if !strings.Contains(m.View(), "L Reload service") {
			t.Fatalf("service help cropped Reload in %s", section.Label)
		}
	}
}
func TestFleetShortcutRejectsReorderedBinding(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.journey, m.service = "fleet", ""
	m.fleet = fleetAppFixture(false, false)
	m.acceptPageSelection(m.ticket())
	m, _ = shortcutKey(m, "Z")
	m.fleet.MutationBindings[1] = m.fleet.MutationBindings[0]
	// Re-admitting the page cannot turn a selected Stop all into Start all.
	m.acceptPageSelection(m.ticket())
	m.navigationItemID = m.navigationSelectedIdentity()
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if cmd != nil || m.draft.Dirty {
		t.Fatal("named fleet shortcut retargeted after binding change")
	}
}

func TestReloadUnavailableRemainsScopedL3UntilEscape(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		for _, failure := range []string{"unavailable", "read-error"} {
			t.Run(fmt.Sprint(size, failure), func(t *testing.T) {
				m := dashboardTestModel()
				m.ctx = context.Background()
				m.width, m.height = size[0], size[1]
				m.journey = "logs"
				m.row, m.scroll = 2, 1
				m.acceptPageSelection(m.ticket())
				m, _ = shortcutKey(m, "L")
				if m.navigationLevel() != 3 || m.navigationTabs() != "" || !strings.Contains(m.View(), "L3") {
					t.Fatal("delayed Reload did not render task scope")
				}
				form := operatorReloadLifecycleFixture()
				reason := "permission_denied"
				form.Capabilities[7].Availability = api.OperatorAvailability{Supported: true, ReasonCode: &reason}
				message := operatorLoaded{Ticket: m.ticket(), Data: form}
				if failure == "read-error" {
					message.Err = &api.OperatorPublicError{Code: "permission_denied"}
				}
				next, cmd := m.Update(message)
				m = next.(operatorModel)
				if cmd != nil || m.draft.Dirty || m.navigationLevel() != 3 || m.navigationTabs() != "" || !strings.Contains(m.View(), "Reload service") || !strings.Contains(m.navigationBreadcrumb(), "L3") {
					t.Fatal("unavailable Reload lost task scope or drafted mutation")
				}
				next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
				m = next.(operatorModel)
				if m.navigationLevel() != 2 || m.journey != "logs" || m.row != 2 || m.scroll != 1 || m.reloadShortcutPending {
					t.Fatal("unavailable Reload Escape failed one-level origin restoration")
				}
			})
		}
	}
}

func TestReloadRetainedEscapePreservesOperationCustody(t *testing.T) {
	m := dashboardTestModel()
	m.ctx = context.Background()
	m.journey = "lifecycle"
	m.navigationTaskOpen = true
	m.reloadShortcutOrigin = &operatorNavigationFrame{Journey: "logs", Service: "demo-api", Row: 2, Scroll: 1}
	ticket := m.ticket()
	m.draft = operatorDraft{Sent: true, Action: "service_reload", Service: "demo-api", Context: m.binding, MutationTicket: &ticket}
	operation := &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "owned-reload", ServiceID: "demo-api", ActionID: "service_reload"}}
	m.operation = operation
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if m.navigationLevel() != 2 || m.journey != "logs" || m.row != 2 || m.operation != operation || !m.draft.Sent || m.draft.MutationTicket == nil || *m.draft.MutationTicket != ticket {
		t.Fatal("retained Reload Escape lost origin or dispatched operation custody")
	}
}

func TestReloadSubmissionRetainsPollAndTerminalRefreshUntilEscape(t *testing.T) {
	op, discovery, _ := terminalRefreshFixture(t)
	op.ActionID = "service_reload"
	m := operatorModel{ctx: context.Background(), epoch: 1, journey: "lifecycle", service: op.ServiceID, focus: 1, binding: selectedOperatorTestContext("a"), discovery: &discovery, navigationTaskOpen: true, reloadShortcutOrigin: &operatorNavigationFrame{Journey: "logs", Service: op.ServiceID, Row: 2, Scroll: 1}}
	ticket := m.ticket()
	m.draft = operatorDraft{Sent: true, Action: op.ActionID, Service: op.ServiceID, Context: m.binding, MutationTicket: &ticket, Preview: &api.OperatorPreview{ServiceID: op.ServiceID, ActionID: op.ActionID}}
	next, command := m.Update(operatorSubmitted{Epoch: m.epoch, Ticket: ticket, Binding: m.binding, Submission: api.OperatorSubmission{Kind: "completed", Operation: op}})
	m = next.(operatorModel)
	if command == nil || !m.pollScheduled || !m.terminalRefreshInFlight || m.operation == nil || m.operation.Operation.OperationID != op.OperationID || m.navigationLevel() != 3 {
		t.Fatal("admitted Reload submission lost authoritative command scheduling or retained status scope")
	}
	batch, ok := command().(tea.BatchMsg)
	if !ok || len(batch) != 2 {
		t.Fatal("submission dropped scheduled terminal refresh or poll command")
	}
	next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if m.navigationLevel() != 2 || m.journey != "logs" || m.row != 2 || !m.pollScheduled || !m.terminalRefreshInFlight || m.operation == nil || m.operation.Operation.OperationID != op.OperationID {
		t.Fatal("Escape presentation restore discarded scheduled operation custody")
	}
}
