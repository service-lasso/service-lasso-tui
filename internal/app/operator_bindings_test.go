package app

import (
	"context"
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
			if !strings.Contains(m.navigationFooter(), "r Restore") || strings.Contains(m.navigationFooter(), "r refresh") {
				t.Fatal("restore gesture mislabeled")
			}
			refreshOnly = false
			updated, command = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'r'}})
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
		for _, key := range []tea.KeyMsg{{Type: tea.KeyF5}, {Type: tea.KeyCtrlR}, {Type: tea.KeyRunes, Runes: []rune{'r'}}} {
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
					for _, binding := range m.scopedBindings() {
						if binding.Label != "" && !strings.Contains(view, binding.Label) {
							t.Fatalf("clipped binding %q\n%s", binding.Label, view)
						}
						for _, key := range binding.Keys {
							if !m.bindingAllowed(key) {
								t.Fatalf("advertised key rejected: %s", key)
							}
						}
					}
					for _, group := range strings.Split(m.operatorGlobalHints(), " · ") {
						if !strings.Contains(view, group) {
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
	if strings.Contains(footer, "n next page") || !strings.Contains(footer, "w Follow") || strings.Contains(footer, "Ctrl+V") {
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
