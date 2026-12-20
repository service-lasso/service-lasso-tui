package app

import (
	"context"
	"encoding/json"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
)

func pinnedModel() operatorModel {
	m := stackFixture()
	m.service = "@tui"
	m.journey = "lifecycle"
	m.lifecycle = &api.OperatorLifecycleAvailability{}
	m.acceptPageSelection(m.ticket())
	return m
}
func pinnedReleaseTestModel(t *testing.T, installed *atomic.Int32) operatorModel {
	t.Helper()
	m := pinnedModel()
	m.ctx = context.Background()
	m.width = 120
	m.height = 32
	binding := m.binding
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/operator/v2/reconciliation-context":
			json.NewEncoder(w).Encode(map[string]any{"contractVersion": "service-lasso-durable-reconciliation-context.v1", "context": binding})
		case "/api/services/@tui/pinned-release/check":
			json.NewEncoder(w).Encode(api.PinnedReleaseCheck{ServiceID: "@tui", CurrentTag: "old", Status: "update_available", CandidateTag: pointerTag("new")})
		case "/api/services/@tui/pinned-release/install":
			installed.Add(1)
			var body struct {
				Tag     string `json:"tag"`
				Confirm bool   `json:"confirm"`
			}
			if err := json.NewDecoder(r.Body).Decode(&body); err != nil {
				t.Errorf("install body: %v", err)
			}
			if body.Tag != "new" || !body.Confirm {
				t.Errorf("wrong confirmed candidate: %+v", body)
			}
			json.NewEncoder(w).Encode(api.PinnedReleaseInstall{ServiceID: "@tui", InstalledTag: "new"})
		default:
			t.Errorf("unexpected request %s", r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	t.Cleanup(server.Close)
	m.client, _ = api.NewClient(server.URL, server.Client(), "private")
	return m
}
func pinnedCandidateModel(t *testing.T) (operatorModel, *atomic.Int32) {
	t.Helper()
	var installed atomic.Int32
	m := pinnedReleaseTestModel(t, &installed)
	cmd := m.beginPinnedRelease()
	if cmd == nil {
		t.Fatal("check was not offered")
	}
	updated, _ := m.Update(cmd())
	m = updated.(operatorModel)
	if m.pinnedRelease == nil || m.pinnedRelease.CandidateTag != "new" {
		t.Fatalf("check lost candidate: %+v", m.pinnedRelease)
	}
	if installed.Load() != 0 {
		t.Fatal("check dispatched install")
	}
	return m, &installed
}
func typePinnedText(t *testing.T, m operatorModel, text string) operatorModel {
	t.Helper()
	for _, r := range text {
		key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{r}}
		if r == ' ' {
			key = tea.KeyMsg{Type: tea.KeySpace}
		}
		updated, cmd := m.Update(key)
		m = updated.(operatorModel)
		if cmd != nil {
			t.Fatalf("typing %q dispatched a command", r)
		}
	}
	return m
}
func TestPinnedReleaseCancelAndStaleResponseNeverInstall(t *testing.T) {
	m := pinnedModel()
	ticket := m.ticket()
	m.pinnedRelease = &operatorPinnedRelease{Ticket: ticket, CurrentTag: "old", CandidateTag: "new"}
	if !strings.Contains(m.View(), "Install this release for @tui?") {
		t.Fatal("missing exact confirmation")
	}
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	if cmd != nil || updated.(operatorModel).pinnedRelease != nil {
		t.Fatal("cancel dispatched")
	}
	m.pinnedRelease = &operatorPinnedRelease{Ticket: ticket, Busy: true}
	m.selection++
	updated, cmd = m.Update(operatorPinnedReleaseResult{Ticket: ticket, Check: api.PinnedReleaseCheck{ServiceID: "@tui", CurrentTag: "old", CandidateTag: pointerTag("new")}})
	if cmd != nil || updated.(operatorModel).pinnedRelease.CandidateTag != "" {
		t.Fatal("stale check supplied candidate")
	}
}
func pointerTag(tag string) *string { return &tag }
func TestPinnedReleaseRefusesHiddenConfirmationAndUnsupportedRows(t *testing.T) {
	m := pinnedModel()
	m.width = 15
	m.height = 24
	state := &operatorPinnedRelease{Ticket: m.ticket(), CurrentTag: "old", CandidateTag: strings.Repeat("x", 100)}
	state.Text = state.phrase()
	m.pinnedRelease = state
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease.Installing {
		t.Fatal("hidden tag installed")
	}
	if m.pinnedRelease.Error != "Enlarge the terminal to review the complete release before installing." {
		t.Fatalf("hidden tag error = %q", m.pinnedRelease.Error)
	}
	m = pinnedModel()
	m.service = "@java"
	if m.pinnedReleaseRow() {
		t.Fatal("runtime provider offered client updates")
	}
}

func TestPinnedReleaseRequiresCheckThenExplicitConfirmation(t *testing.T) {
	m, installed := pinnedCandidateModel(t)
	if m.pinnedRelease.Text != "" {
		t.Fatal("phrase editor was pre-filled")
	}
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd != nil || installed.Load() != 0 {
		t.Fatal("bare Enter dispatched an install")
	}
	if m.pinnedRelease == nil || !strings.Contains(m.View(), "Type the exact phrase to install.") {
		t.Fatal("bare Enter did not show the phrase instruction")
	}
	wrong := "install @tui wrong"
	m = typePinnedText(t, m, wrong)
	updated, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd != nil || installed.Load() != 0 {
		t.Fatal("wrong phrase dispatched an install")
	}
	if !strings.Contains(m.View(), "Type the exact phrase to install.") {
		t.Fatal("wrong phrase did not show the phrase instruction")
	}
	updated, cmd = m.Update(tea.KeyMsg{Type: tea.KeyCtrlU})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease.Text != "" {
		t.Fatal("ctrl+u did not clear the phrase")
	}
	m = typePinnedText(t, m, "install @tui new")
	updated, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd == nil || installed.Load() != 0 || !m.pinnedRelease.Installing || !m.pinnedRelease.Busy {
		t.Fatal("exact phrase did not defer the single install command")
	}
	updated, _ = m.Update(cmd())
	m = updated.(operatorModel)
	if installed.Load() != 1 || m.pinnedRelease.InstalledTag != "new" || !strings.Contains(m.View(), "next client launch") {
		t.Fatal("installed result missing")
	}
	_, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	if cmd != nil {
		t.Fatal("installed release replayed")
	}
}

func TestPinnedReleaseEscDeclinesWithoutInstall(t *testing.T) {
	m, installed := pinnedCandidateModel(t)
	m = typePinnedText(t, m, "install @tui new")
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease != nil || installed.Load() != 0 {
		t.Fatal("Esc dispatched an install")
	}
}

func TestPinnedReleasePastedQStaysInPhraseEditor(t *testing.T) {
	m, installed := pinnedCandidateModel(t)
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'q'}, Paste: true})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease == nil || m.pinnedRelease.Text != "q" {
		t.Fatal("q left the phrase editor or dispatched")
	}
	if installed.Load() != 0 {
		t.Fatal("q dispatched an install")
	}
}

func TestPinnedReleaseSharedShellCompactCompleteReview(t *testing.T) {
	m, installed := pinnedCandidateModel(t)
	m.width, m.height = 80, 24
	m.pinnedRelease.Text = m.pinnedRelease.phrase()
	view := m.View()
	for _, want := range []string{"Service Lasso", "New releases", "Current old", "New new", "Phrase: install @tui new", "Confirmation: install @tui new"} {
		if !strings.Contains(view, want) {
			t.Fatalf("compact review hid %q: %s", want, view)
		}
	}
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd == nil || !m.pinnedRelease.Installing {
		t.Fatal("complete compact review was blocked")
	}
	updated, _ = m.Update(cmd())
	m = updated.(operatorModel)
	if installed.Load() != 1 || m.pinnedRelease.InstalledTag != "new" {
		t.Fatal("compact install did not preserve verified single request")
	}
}
func TestPinnedReleaseSharedShellHiddenHeightRefusesInstall(t *testing.T) {
	m, installed := pinnedCandidateModel(t)
	m.width, m.height = 80, 8
	m.pinnedRelease.Text = m.pinnedRelease.phrase()
	updated, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = updated.(operatorModel)
	if cmd != nil || m.pinnedRelease.Installing || installed.Load() != 0 {
		t.Fatal("hidden shared-shell review installed")
	}
	if !strings.Contains(m.pinnedRelease.Error, "Enlarge") {
		t.Fatal("hidden review lacked resize guidance")
	}
}
