package app

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestScopedRefresh259ConfigBackupsPreservesScopeAndRestore(t *testing.T) {
	for _, key := range []tea.KeyMsg{{Type: tea.KeyF5}, {Type: tea.KeyCtrlR}} {
		t.Run(key.String(), func(t *testing.T) {
			var executes, reads atomic.Int32
			refreshOnly := true
			original := configHistoryAppHandler(t, selectedOperatorTestContext("a"), 0, &executes)
			m := configHistoryAppModel(t, func(w http.ResponseWriter, r *http.Request) {
				if r.Header.Get("x-service-lasso-admin-token") != "token" {
					t.Error("changed read authorization")
				}
				if refreshOnly && r.Method != "GET" {
					t.Error("refresh sent a mutation")
				}
				if r.URL.Path == "/api/operator/v2/services/demo-api/config/backups" {
					reads.Add(1)
				}
				original(w, r)
			})
			runConfigHistoryCommand(t, &m, m.loadConfigHistory(nil))
			m.row = m.configHistoryBackupOffset()
			selected := m.row
			m.errorText = "previous read failed"
			updated, command := m.Update(key)
			m = updated.(operatorModel)
			if command == nil || m.configTab != 1 || m.journey != "config" || m.service != "demo-api" || m.row != selected || m.configHistory.Restore != nil {
				t.Fatal("refresh changed scope or opened restore")
			}
			runConfigHistoryCommand(t, &m, command)
			if reads.Load() != 2 || executes.Load() != 0 || !m.pageSelectionCurrent() || m.configTab != 1 || m.row != selected || m.loading || m.errorText != "" {
				t.Fatalf("refresh admission lost scope: reads=%d row=%d error=%s", reads.Load(), m.row, m.errorText)
			}
			if !strings.Contains(m.navigationFooter(), "B Restore") || strings.Contains(m.navigationFooter(), "r refresh") {
				t.Fatal("restore gesture mislabeled")
			}
			refreshOnly = false
			updated, command = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'B'}})
			m = updated.(operatorModel)
			if command == nil {
				t.Fatal("legacy guarded restore unreachable")
			}
			runConfigHistoryCommand(t, &m, command)
			if m.configHistory.Restore == nil || executes.Load() != 0 {
				t.Fatal("r did not retain guarded preview")
			}
		})
	}
}

func TestScopedRefresh259ReadsL1AndL2OriginalSelection(t *testing.T) {
	for _, journey := range []string{"overview", "detail"} {
		for _, key := range []tea.KeyMsg{{Type: tea.KeyF5}, {Type: tea.KeyCtrlR}} {
			t.Run(journey+key.String(), func(t *testing.T) {
				reads := 0
				server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
					reads++
					expected := "/api/operator/v2/services"
					if journey == "detail" {
						expected += "/root"
					}
					if r.Method != "GET" || r.URL.Path != expected || r.Header.Get("x-service-lasso-admin-token") != "read-owner" {
						t.Errorf("changed read contract: %s %s", r.Method, r.URL.Path)
					}
					configHistoryError(w, 503, "source_unavailable")
				}))
				defer server.Close()
				client, err := api.NewClient(server.URL, server.Client(), "read-owner")
				if err != nil {
					t.Fatal(err)
				}
				_, discovery, _ := terminalRefreshFixture(t)
				discovery.Capabilities = append(discovery.Capabilities, api.OperatorCapability{ID: "read_overview", Availability: api.OperatorAvailability{Supported: true, Available: true}})
				m := operatorModel{ctx: context.Background(), client: client, discovery: &discovery, journey: journey, focus: 1, row: 2, scroll: 1, binding: selectedOperatorTestContext("a")}
				if journey == "detail" {
					m.service = "root"
				}
				updated, command := m.Update(key)
				m = updated.(operatorModel)
				if command == nil || m.row != 2 || m.scroll != 1 {
					t.Fatal("refresh missing or moved presentation")
				}
				updated, _ = m.Update(command())
				m = updated.(operatorModel)
				if reads != 1 || m.errorText == "" || m.loading || m.pageSelectionCurrent() {
					t.Fatal("failed read gained admission or was hidden")
				}
			})
		}
	}
}

func TestScopedBindings259FooterCompleteInActualRenderers(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		for _, kind := range []string{"stack", "overview", "dependencies", "terminal", "logs", "config", "warning"} {
			for _, last := range []bool{false, true} {
				t.Run(fmt.Sprint(size, kind, last), func(t *testing.T) {
					m := stackFixture()
					m.width, m.height = size[0], size[1]
					if kind != "stack" {
						m = serviceDetailsModel(size[0], size[1])
						m.ctx = context.Background()
						if kind == "dependencies" {
							m.detailTab = 1
							m.detail.Dependencies = []api.OperatorEdge{{FromServiceID: m.service, ToServiceID: "peer", Kind: "runtime", State: "available"}}
						}
						if kind == "terminal" {
							m.detailTab = 3
						}
						if kind == "logs" {
							m.journey = "logs"
							m.logs = operatorPageState[api.OperatorLogRow]{Snapshot: "snap", Rows: []api.OperatorLogRow{{RowID: "row", Text: "selected preview sentinel", Stream: "stdout"}}, Complete: true}
							m.acceptPageSelection(m.ticket())
						}
						if kind == "config" {
							m.journey = "config"
							form := configHistoryFormFixture()
							m.config = &form
							m.acceptPageSelection(m.ticket())
						}
						if kind == "warning" {
							m.warning = "retained warning sentinel"
						}
					}
					if last {
						m.row = max(0, m.rowCount()-1)
					}
					view := ansi.Strip(m.View())
					if len(strings.Split(view, "\n")) > m.height {
						t.Fatalf("height overflow\n%s", view)
					}
					for _, line := range strings.Split(view, "\n") {
						if ansi.StringWidth(line) > m.width {
							t.Fatalf("width overflow %q", line)
						}
					}
					helpView := m.operatorHelpView()
					stackChrome := m.stackScreenEligible()
					footerLine := ""
					if lines := strings.Split(view, "\n"); len(lines) > 0 {
						footerLine = lines[len(lines)-1]
					}
					if m.serviceSectionChrome() {
						groups, help := m.serviceFooterParts(m.width)
						for _, group := range groups {
							if !strings.Contains(footerLine, group) {
								t.Fatalf("service footer omitted %q: %q", group, footerLine)
							}
						}
						if help != "" && !strings.HasSuffix(footerLine, help) {
							t.Fatalf("service footer help not right aligned: %q", footerLine)
						}
						if strings.Contains(footerLine, "Ctrl+C") {
							t.Fatalf("service footer showed unlabeled Ctrl+C: %q", footerLine)
						}
					}
					for _, binding := range m.scopedBindings() {
						if binding.Label != "" && !strings.Contains(view, binding.Label) && !((m.serviceSectionChrome() || stackChrome) && strings.Contains(helpView, binding.Label)) {
							t.Fatalf("clipped binding %q\n%s", binding.Label, view)
						}
						for _, key := range binding.Keys {
							if !m.bindingAllowed(key) {
								t.Fatalf("advertised key rejected: %s", key)
							}
						}
					}
					for _, group := range strings.Split(m.operatorGlobalHints(), " · ") {
						if !strings.Contains(view, group) && !((m.serviceSectionChrome() || stackChrome) && strings.Contains(helpView, group)) {
							t.Fatalf("clipped global %q\n%s", group, view)
						}
					}
					if kind == "logs" && !strings.Contains(view, "selected preview sentinel") {
						t.Fatal("lost selected log preview")
					}
					if kind == "warning" && !strings.Contains(view, "retained warning sentinel") {
						t.Fatal("lost warning")
					}
				})
			}
		}
	}
}

func TestScopedBindings259UnavailableLocalKeys(t *testing.T) {
	m := stackFixture()
	m.journey = "logs"
	m.service = "root"
	m.operation = nil
	m.loading = false
	footer := m.navigationFooter()
	if strings.Contains(footer, "n next page") || strings.Contains(footer, "w Follow") || strings.Contains(footer, "Ctrl+V") {
		t.Fatalf("incorrect logs scope %s", footer)
	}
	m.service = ""
	if m.bindingAllowed("w") {
		t.Fatal("global logs acquired service follow")
	}
	m.navigationTaskOpen = true
	if m.bindingAllowed("f5") || m.bindingAllowed("ctrl+r") || !strings.Contains(m.navigationFooter(), "r status") {
		t.Fatal("L3 status changed")
	}
}

func TestScopedBindings259L3OwnerParity(t *testing.T) {
	for _, kind := range []string{"register", "catalog", "restore", "search", "config", "schema", "setup-review", "inspection", "cancel", "retained"} {
		t.Run(kind, func(t *testing.T) {
			m := configChrome249(t)
			m.width, m.height = 80, 24
			var text func() string
			switch kind {
			case "register":
				m.journey = "register"
				m.registerForm = &operatorRegisterForm{Field: 1, Tag: "ab"}
				text = func() string { return m.registerForm.Tag }
			case "catalog":
				m.journey = "catalog"
				m.catalogInstall = &operatorCatalogInstall{Preview: &api.OperatorCatalogPreview{}, Text: "ab"}
				text = func() string { return m.catalogInstall.Text }
			case "restore":
				plan := configHistoryPlanFixture()
				m.configHistory.Restore = &operatorConfigRestore{Plan: &plan, Text: "ab"}
				text = func() string { return m.configHistory.Restore.Text }
			case "search":
				m.journey = "logs"
				m.logSearchDraft = &operatorDraft{Text: "ab", Cursor: 2}
				text = func() string { return m.logSearchDraft.Text }
			case "config":
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
			case "schema":
				m.journey = "declared_actions"
				m.actions = &api.OperatorActionForm{Availability: api.OperatorAvailability{Available: true}, Actions: []api.OperatorAction{{ActionID: "inspect"}}}
				m.acceptPageSelection(m.ticket())
				m.moveDeclaredInspection(true)
			case "setup-review":
				m.draft = operatorDraft{Dirty: true, Action: "setup_step_run", SetupReview: true}
			case "inspection":
				m.navigationInspection = "read-only observation"
			case "cancel":
				m.cancelReviewID = "operation"
			case "retained":
				m.navigationTaskOpen = true
			}
			footer := m.navigationFooter()
			if kind == "register" || kind == "catalog" || kind == "restore" {
				if strings.Contains(footer, "cursor") || !strings.Contains(footer, "Backspace") {
					t.Fatal("append-only owner acquired cursor hint")
				}
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyLeft})
				if text() != "ab" {
					t.Fatal("append-only Left changed input")
				}
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyBackspace})
				if text() != "a" {
					t.Fatal("advertised Backspace not handled")
				}
			}
			if kind == "schema" || kind == "setup-review" || kind == "inspection" || kind == "retained" || kind == "cancel" {
				if strings.Contains(footer, "Enter") {
					t.Fatalf("read/status owner falsely advertises Enter: %s", footer)
				}
				before := m.declaredReadOffset
				updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
				m = updated.(operatorModel)
				if cmd != nil || m.draft.Sent || m.declaredReadOffset != before {
					t.Fatal("read/status Enter dispatched")
				}
			}
			if kind == "schema" {
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyDown})
				if m.declaredReadOffset != 1 {
					t.Fatal("advertised read-only scroll not handled")
				}
			}
			if kind == "register" {
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
				if m.registerForm.Field != 2 {
					t.Fatal("advertised Enter next not handled")
				}
			}
			if kind == "search" {
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyLeft})
				if m.logSearchDraft.Cursor != 1 {
					t.Fatal("advertised search cursor not handled")
				}
			}
			if kind == "config" {
				if strings.Count(m.View(), "Enter review all changes") != 1 || !strings.Contains(footer, "Alt+Enter stage") {
					t.Fatal("config review/stage hint lost")
				}
			}
			// Help uses the same owner declaration even though host globals are enabled
			// while the overlay is open. Scope/input ownership itself remains unchanged.
			help := m.operatorHelpView()
			for _, binding := range m.scopedBindings() {
				if binding.Label != "" && !strings.Contains(help, binding.Label) {
					t.Fatalf("Help lost owner hint %q", binding.Label)
				}
			}
		})
	}
}

func TestScopedBindings259DraftAdmissionSharedWithReducer(t *testing.T) {
	for _, kind := range []string{"ready", "readonly", "unavailable", "pending-operation", "storage-custody", "declared-unavailable"} {
		t.Run(kind, func(t *testing.T) {
			m := configChrome249(t)
			switch kind {
			case "readonly":
				m.config.Fields[0].Readonly = true
			case "unavailable":
				m.config.Fields[0].Availability.Available = false
			case "pending-operation":
				op, _, _ := terminalRefreshFixture(t)
				op.Status = "running"
				op.Phase = "executing"
				op.Outcome = nil
				m.operation = &api.OperatorReadback{Operation: op}
			case "storage-custody":
				m.custodyBlocked = true
			case "declared-unavailable":
				m.journey = "declared_actions"
				m.actions = &api.OperatorActionForm{Availability: api.OperatorAvailability{Available: true}, Actions: []api.OperatorAction{{ActionID: "denied"}}}
				m.acceptPageSelection(m.ticket())
			}
			expected := kind == "ready"
			if m.canStartDraft() != expected || strings.Contains(m.navigationFooter(), "Enter task") != expected {
				t.Fatal("draft admission and footer disagree")
			}
			updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = updated.(operatorModel)
			if cmd != nil || m.draft.Dirty != expected {
				t.Fatal("actual e dispatch disagrees with shared admission")
			}
		})
	}
}

func TestScopedBindings259PinnedBusyRetainsCustody(t *testing.T) {
	m := configChrome249(t)
	m.pinnedRelease = &operatorPinnedRelease{Ticket: m.ticket(), Busy: true}
	if footer := m.navigationFooter(); strings.Contains(footer, "Esc") || strings.Contains(footer, "Enter") {
		t.Fatalf("busy release falsely offers escape or execution: %s", footer)
	}
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease == nil || !m.pinnedRelease.Busy {
		t.Fatal("busy release escaped custody")
	}
}

func TestScopedBindings259PinnedCheckEntryKeys(t *testing.T) {
	for _, key := range []tea.KeyMsg{{Type: tea.KeyEnter}} {
		for _, blocked := range []bool{false, true} {
			t.Run(fmt.Sprint(key.String(), blocked), func(t *testing.T) {
				var installs atomic.Int32
				m := pinnedReleaseTestModel(t, &installs)
				m.width, m.height = 80, 24
				if blocked {
					m.custodyBlocked = true
				}
				footer := m.navigationFooter()
				for _, label := range []string{"Enter task"} {
					if strings.Contains(footer, label) == blocked {
						t.Fatalf("pinned readiness hint mismatch: %s", footer)
					}
				}
				updated, cmd := m.Update(key)
				m = updated.(operatorModel)
				if blocked {
					if cmd != nil || m.pinnedRelease != nil {
						t.Fatal("pinned check escaped custody")
					}
					return
				}
				if cmd == nil || m.pinnedRelease == nil || !m.pinnedRelease.Busy {
					t.Fatal("pinned check entry key lost")
				}
				updated, _ = m.Update(cmd())
				m = updated.(operatorModel)
				if m.pinnedRelease == nil || m.pinnedRelease.CandidateTag != "new" || m.pinnedRelease.Busy || installs.Load() != 0 {
					t.Fatal("pinned check did not read candidate without install")
				}
			})
		}
	}
}

func TestScopedBindings259HistoryContinuationAdmission(t *testing.T) {
	for _, state := range []string{"current", "failed-read", "foreign-selection", "unloaded"} {
		t.Run(state, func(t *testing.T) {
			m := configChrome249(t)
			m.configTab = 1
			cursor := "retained-history-continuation"
			m.configHistory = operatorConfigHistoryState{Loaded: true, Next: &cursor}
			m.acceptPageSelection(m.ticket())
			switch state {
			case "failed-read":
				m.acceptConfigHistoryLoaded(operatorConfigHistoryLoaded{Ticket: m.ticket(), Err: &api.OperatorPublicError{Code: "snapshot_expired"}})
			case "foreign-selection":
				m.service = "other-service"
			case "unloaded":
				m.configHistory.Loaded = false
			}
			current := state == "current"
			if strings.Contains(m.navigationFooter(), "n next page") != current {
				t.Fatal("history continuation hint ignored read admission")
			}
			updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'n'}})
			m = updated.(operatorModel)
			if (cmd != nil) != current || m.loading != current {
				t.Fatal("history continuation reducer ignored shared admission")
			}
			if m.configHistory.Next == nil || *m.configHistory.Next != cursor {
				t.Fatal("rejected continuation erased retained evidence")
			}
		})
	}
}

func TestScopedBindings259RestoreHintUsesOriginalReadiness(t *testing.T) {
	for _, diff := range []bool{false, true} {
		for _, custody := range []bool{false, true} {
			t.Run(fmt.Sprint(diff, custody), func(t *testing.T) {
				var executes atomic.Int32
				m := configHistoryAppModel(t, configHistoryAppHandler(t, selectedOperatorTestContext("a"), 0, &executes))
				runConfigHistoryCommand(t, &m, m.loadConfigHistory(nil))
				m.row = m.configHistoryBackupOffset()
				if diff {
					d := configHistoryDiffFixture()
					m.configHistory.Diff = &d
				}
				m.custodyBlocked = custody
				if strings.Contains(m.navigationFooter(), "B Restore") == custody {
					t.Fatal("Restore hint ignored original readiness")
				}
				updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'B'}})
				m = updated.(operatorModel)
				if custody {
					if cmd != nil || m.configHistory.Restore != nil || m.loading {
						t.Fatal("restore preview escaped custody")
					}
					return
				}
				if cmd == nil {
					t.Fatal("eligible restore preview lost")
				}
				runConfigHistoryCommand(t, &m, cmd)
				if m.configHistory.Restore == nil || executes.Load() != 0 {
					t.Fatal("Restore gesture bypassed existing preview/phrase contract")
				}
			})
		}
	}
}

func TestScopedBindings259ReloadPendingHasOnlyEscape(t *testing.T) {
	m := stackFixture()
	m.journey = "lifecycle"
	m.reloadShortcutPending = true
	m.loading = true
	m.pendingLifecycleAction = "service_reload"
	for _, key := range []tea.KeyMsg{{Type: tea.KeyEnter}, {Type: tea.KeyF5}, {Type: tea.KeyCtrlR}, {Type: tea.KeyRunes, Runes: []rune{'r'}}, {Type: tea.KeyRunes, Runes: []rune{'L'}}} {
		updated, cmd := m.Update(key)
		m = updated.(operatorModel)
		if cmd != nil || !m.reloadShortcutPending || m.draft.Dirty || m.navigationFooter() != "Esc back" {
			t.Fatal("Reload availability escaped pending-task ownership")
		}
	}
	help := m.operatorHelpView()
	for _, wrong := range []string{"Enter continue", "r status", "Ctrl+V", "F5/Ctrl+R", "L Reload"} {
		if strings.Contains(help, wrong) {
			t.Fatalf("pending Reload Help falsely advertises %s", wrong)
		}
	}
}

func TestScopedBindings259HelpReflectsPauseFollowAndContinuation(t *testing.T) {
	m := stackFixture()
	m.width, m.height = 80, 24
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeySpace})
	if !m.overviewPaused || !strings.Contains(m.operatorHelpView(), "Space Resume") {
		t.Fatal("paused Stack lost truthful shared Resume hint")
	}
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{Status: "running"}}
	if strings.Contains(m.operatorHelpView(), "Space ") || strings.Contains(m.operatorHelpView(), "Pause/resume") {
		t.Fatal("operation-owned Stack advertises unavailable pause")
	}
	m.operation = nil
	cursor := "next-observation"
	m.services.Next = &cursor
	m.services.Expiry = "2099-12-15T00:00:00.000Z"
	if !strings.Contains(m.operatorHelpView(), "n next page") {
		t.Fatal("admitted continuation lost Help hint")
	}
	m.services.Stale = true
	if strings.Contains(m.operatorHelpView(), "n next page") {
		t.Fatal("stale continuation advertised in Help")
	}
	m.services.Stale = false
	m = logsFollowTestModel()
	m.enterLogViewer()
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'f'}})
	m = updated.(operatorModel)
	if cmd == nil || !m.followLogs || !strings.Contains(m.operatorHelpView(), "f Pause") || !strings.Contains(m.View(), "f Pause") {
		t.Fatal("active service follow lost truthful shared stop hint")
	}
	updated, cmd = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'f'}})
	m = updated.(operatorModel)
	if cmd != nil || m.followLogs || !strings.Contains(m.operatorHelpView(), "f Follow") {
		t.Fatal("follow stop gesture changed")
	}
	m.leaveLogViewer()
	m.service = ""
	m.acceptPageSelection(m.ticket())
	if strings.Contains(m.operatorHelpView(), "f Follow") || strings.Contains(m.operatorHelpView(), "Follow reads") {
		t.Fatal("global logs advertise service follow")
	}
}

func TestScopedBindings259ShortcutHintsShareReadGuards(t *testing.T) {
	for _, journey := range []string{"fleet", "logs"} {
		for _, blocked := range []string{"loading", "no-admission", "form-failed", "custody"} {
			if journey == "logs" && blocked == "form-failed" {
				continue
			} // Logs use page admission, not form-failure markers.
			t.Run(journey+blocked, func(t *testing.T) {
				m := stackFixture()
				m.journey = journey
				m.fleet = fleetAppFixture(true, false)
				keys := []string{"L"}
				if journey == "fleet" {
					m.service = ""
					keys = []string{"A", "Z"}
				}
				m.acceptPageSelection(m.ticket())
				switch blocked {
				case "loading":
					m.loading = true
				case "no-admission":
					m.binding = selectedOperatorTestContext("b")
				case "form-failed":
					m.markFormReadFailed()
				case "custody":
					m.custodyBlocked = true
				}
				for _, key := range keys {
					if m.bindingAllowed(key) || strings.Contains(m.navigationFooter(), key+" ") {
						t.Fatalf("blocked shortcut %s advertised", key)
					}
					updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)})
					m = updated.(operatorModel)
					if cmd != nil || m.reloadShortcutPending || m.navigationParent != nil || m.draft.Dirty {
						t.Fatal("blocked shortcut escaped shared read guard")
					}
				}
			})
		}
	}
}

func TestScopedBindings259SingletonArrowsPreserveNamedFleetAction(t *testing.T) {
	for _, shortcut := range []string{"A", "Z"} {
		t.Run(shortcut, func(t *testing.T) {
			m := stackFixture()
			m.ctx = context.Background()
			m.journey, m.service, m.row = "fleet", "", 1
			m.fleet = fleetAppFixture(true, false)
			m.acceptPageSelection(m.ticket())
			m, _ = shortcutKey(m, shortcut)
			action, row, item, request, selection := m.fleetShortcutAction, m.row, m.navigationItemID, m.request, m.selection
			if action == "" || m.navigationLevel() != 2 || len(m.navigationSections()) != 1 {
				t.Fatal("fixture did not enter named Fleet item")
			}
			for _, arrow := range []tea.KeyType{tea.KeyLeft, tea.KeyRight} {
				updated, cmd := m.Update(tea.KeyMsg{Type: arrow})
				m = updated.(operatorModel)
				if cmd != nil || m.fleetShortcutAction != action || m.row != row || m.navigationItemID != item || m.request != request || m.selection != selection || m.loading || !m.pageSelectionCurrent() {
					t.Fatal("unadvertised singleton arrow reloaded or retargeted named Fleet action")
				}
			}
			updated, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = updated.(operatorModel)
			if !m.draft.Dirty || m.draft.Action != action || m.draft.Sent {
				t.Fatal("singleton arrows changed subsequent named Enter behavior")
			}
		})
	}
}

func TestScopedBindings259StackEnterUsesOriginalReadAdmission(t *testing.T) {
	for _, state := range []string{"current", "stale", "expired"} {
		t.Run(state, func(t *testing.T) {
			m := stackFixture()
			m.ctx = context.Background()
			m.width, m.height = 80, 24
			if state == "stale" {
				m.services.Stale = true
			}
			if state == "expired" {
				m.services.Expiry = "2020-12-15T00:00:00.000Z"
			}
			admitted := state == "current"
			if strings.Contains(m.navigationFooter(), "Enter open") != admitted || strings.Contains(m.operatorHelpView(), "Enter open") != admitted {
				t.Fatal("Stack Enter hint disagrees with original read admission")
			}
			service, row, request := m.service, m.row, m.request
			updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = updated.(operatorModel)
			if admitted {
				if m.navigationLevel() != 2 || m.service != "demo-api" {
					t.Fatal("current Stack Enter was lost")
				}
				return
			}
			if cmd != nil || m.navigationLevel() != 1 || m.service != service || m.row != row || m.request != request || m.navigationParent != nil {
				t.Fatal("stale Stack Enter escaped original read guard")
			}
		})
	}
}

func TestScopedBindings259ReloadStatusReadPreservesOnlyReturnFrame(t *testing.T) {
	for _, originJourney := range []string{"logs", "config"} {
		for _, admitted := range []bool{false, true} {
			t.Run(fmt.Sprint(originJourney, admitted), func(t *testing.T) {
				var executes atomic.Int32
				statusReads, posts := 0, 0
				history := configHistoryAppHandler(t, selectedOperatorTestContext("a"), 0, &executes)
				m := configHistoryAppModel(t, func(w http.ResponseWriter, r *http.Request) {
					if r.Method != "GET" {
						posts++
						t.Error("status read dispatched availability/preview execution")
					}
					write := func(data any) {
						_ = json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T00:00:00.000Z", Data: data})
					}
					switch r.URL.Path {
					case "/api/operator/v2/services/demo-api/lifecycle-availability":
						statusReads++
						write(operatorReloadLifecycleFixture())
					case "/api/operator/v2/services/demo-api/logs":
						rows := []api.OperatorLogRow{}
						for i := 0; i < 3; i++ {
							rows = append(rows, api.OperatorLogRow{RowID: fmt.Sprint("log", i), ServiceID: "demo-api", Stream: "stdout", RunID: "run", Time: "2026-12-15T00:00:00.000Z", Text: fmt.Sprint("line", i)})
						}
						write(api.OperatorPage[api.OperatorLogRow]{SnapshotID: "logs", SourceRevision: "revision", Rows: rows, ExpiresAt: "2099-12-15T00:00:00.000Z"})
					default:
						history(w, r)
					}
				})
				m.discovery.Capabilities = append(m.discovery.Capabilities, api.OperatorCapability{ID: "read_logs", Availability: api.OperatorAvailability{Supported: true, Available: true}})
				row := 2
				tab := 0
				if originJourney == "config" {
					runConfigHistoryCommand(t, &m, m.loadConfigHistory(nil))
					row = m.configHistoryBackupOffset()
					tab = 1
				}
				origin := &operatorNavigationFrame{Journey: originJourney, Service: "demo-api", Row: row, Scroll: 1, ConfigTab: tab}
				m.journey, m.configTab, m.row = "lifecycle", 0, 7
				m.navigationTaskOpen = true
				m.reloadShortcutOrigin = origin
				m.acceptPageSelection(m.ticket())
				ticket := m.ticket()
				m.draft = operatorDraft{Sent: true, Dirty: true, Action: "service_reload", Service: m.service, Context: m.binding, MutationTicket: &ticket}
				op, _, _ := terminalRefreshFixture(t)
				op.ServiceID = "demo-api"
				op.Targets = []string{"demo-api"}
				op.ActionID = "service_reload"
				op.Status = "running"
				op.Phase = "executing"
				op.Outcome = nil
				if !op.Valid() {
					t.Fatal("invalid retained Reload operation fixture")
				}
				m.operation = &api.OperatorReadback{Operation: op}
				m.draft.Preview = &api.OperatorPreview{Scope: op.Scope, ServiceID: op.ServiceID, ActionID: op.ActionID}
				if admitted {
					next, _ := m.Update(operatorSubmitted{Epoch: m.epoch, Ticket: ticket, Binding: m.binding, Submission: api.OperatorSubmission{Kind: "accepted", Operation: op}})
					m = next.(operatorModel)
					if m.draft.Sent || m.draft.Dirty || !m.navigationRetainedStatus() || m.reloadShortcutOrigin != origin {
						t.Fatal("admitted fixture did not clear draft inside retained Reload scope")
					}
				}
				owner := m.operation
				m.pollScheduled = true
				updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'r'}})
				m = updated.(operatorModel)
				if cmd == nil || m.reloadShortcutOrigin != origin || m.pendingLifecycleAction != "" || m.reloadShortcutPending {
					t.Fatal("status read lost return frame or revived pending authority")
				}
				if next := runConfigHistoryCommand(t, &m, cmd); next != nil {
					t.Fatal("status read scheduled a new availability/preview workflow")
				}
				if m.reloadShortcutOrigin != origin || m.operation != owner || (m.draft.Sent == admitted) || !m.pollScheduled || statusReads != 1 || posts != 0 || executes.Load() != 0 {
					t.Fatal("ordinary status GET changed Reload custody or dispatched an operation")
				}
				if !admitted && (m.draft.MutationTicket == nil || *m.draft.MutationTicket != ticket) {
					t.Fatal("status read changed original unsatisfied request ticket")
				}
				updated, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
				m = updated.(operatorModel)
				if cmd == nil || m.navigationLevel() != 2 || m.journey != originJourney || m.row != row || m.configTab != tab || m.operation != owner || !m.pollScheduled {
					t.Fatal("status read Escape lost original section or custody")
				}
				runConfigHistoryCommand(t, &m, cmd)
				if m.row != row || m.configTab != tab || m.operation != owner || posts != 0 || executes.Load() != 0 {
					t.Fatal("fresh Escape read changed original row/custody")
				}
			})
		}
	}
}

func TestScopedBindings259PeerBracketsAndSingletonBar(t *testing.T) {
	for _, journey := range []string{"inbox", "queue", "audit", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "register"} {
		m := stackFixture()
		m.ctx = context.Background()
		m.service = ""
		m.journey = journey
		m.acceptPageSelection(m.ticket())
		if m.bindingAllowed("]") || m.bindingAllowed("[") || strings.Contains(m.navigationFooter(), "[/]") || strings.Contains(m.navigationFooter(), "←/→") {
			t.Fatalf("%s Main panel advertises Views-tree keys", journey)
		}
		next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{']'}})
		mMain := next.(operatorModel)
		if mMain.journey != journey || mMain.navigationLevel() != 1 || mMain.railFocused {
			t.Fatal("Main bracket escaped its panel")
		}
		m = railFocusKey(t, m, "tab")
		if !m.bindingAllowed("]") {
			t.Fatalf("%s peer bracket binding missing while Views focused", journey)
		}
		next, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{']'}})
		m = next.(operatorModel)
		if m.journey == journey || m.navigationLevel() != 1 || !m.railFocused {
			t.Fatal("declared peer bracket did not stay at L1 in Views")
		}
		m.navigationParent = &operatorNavigationFrame{Journey: m.journey}
		if m.bindingAllowed("]") || strings.Contains(m.navigationFooter(), "[/]") || strings.Contains(m.navigationTabs(), "o ") || strings.Contains(m.navigationFooter(), "←/→") {
			t.Fatal("singleton item advertises nonexistent sections or peers")
		}
	}
}

func TestScopedBindings259InvalidationStillRetiresPendingReload(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey = "lifecycle"
	m.reloadShortcutPending = true
	m.pendingLifecycleAction = "service_reload"
	m.reloadShortcutOrigin = &operatorNavigationFrame{Journey: "logs", Service: m.service, Row: 1}
	original := m.ticket()
	m.refreshScopedRead()
	if m.reloadShortcutOrigin != nil || m.reloadShortcutPending || m.pendingLifecycleAction != "" || m.current(original) {
		t.Fatal("read invalidation retained pending Reload authority")
	}
}
