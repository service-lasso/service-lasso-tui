package app

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func paletteType(m operatorModel, text string) operatorModel {
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(text)})
	return next.(operatorModel)
}
func TestPaletteOpenKeysAndEscapePreserveSelection(t *testing.T) {
	for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlK}, {Type: tea.KeyRunes, Runes: []rune{':'}}} {
		m := stackFixture()
		m.row, m.scroll = 1, 1
		next, cmd := m.Update(key)
		opened := next.(operatorModel)
		if cmd != nil || opened.palette == nil || opened.journey != m.journey || opened.row != 1 {
			t.Fatal("opening palette changed selection or dispatched work")
		}
		if !strings.Contains(opened.View(), "Command palette") {
			t.Fatal("palette not rendered")
		}
		next, cmd = opened.Update(tea.KeyMsg{Type: tea.KeyEsc})
		closed := next.(operatorModel)
		if cmd != nil || closed.palette != nil || closed.row != 1 || closed.scroll != 1 || closed.journey != m.journey {
			t.Fatal("cancel did not preserve original selection")
		}
	}
}
func TestPaletteFuzzyServiceAndViewJumpOnlyRead(t *testing.T) {
	for _, tc := range []struct{ query, journey, service, path string }{
		{"dmwb", "detail", "demo-web", "/api/operator/v2/services/demo-web"},
		{"gph", "graph", "", "/api/operator/v2/graph"},
		{"lifecycle", "lifecycle", "demo-api", "/api/operator/v2/services/demo-api/lifecycle-availability"},
	} {
		t.Run(tc.query, func(t *testing.T) {
			requests := []string{}
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				requests = append(requests, r.Method+" "+r.URL.Path)
				w.WriteHeader(403)
			}))
			defer server.Close()
			m := stackFixture()
			m.ctx = context.Background()
			m.discovery.Capabilities = []api.OperatorCapability{{ID: "read_detail", Availability: api.OperatorAvailability{Available: true}}, {ID: "read_graph", Availability: api.OperatorAvailability{Available: true}}}
			var err error
			m.client, err = api.NewClient(server.URL, server.Client(), "fixture-token")
			if err != nil {
				t.Fatal(err)
			}
			m.openPalette()
			m = paletteType(m, tc.query)
			if len(m.palette.matches()) == 0 {
				t.Fatal("fuzzy result absent")
			}
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			opened := next.(operatorModel)
			if opened.palette != nil || opened.journey != tc.journey || opened.service != tc.service || opened.draft.Dirty || opened.draft.Preview != nil || cmd == nil {
				t.Fatalf("unexpected read navigation: %s %s", opened.journey, opened.service)
			}
			cmd()
			if len(requests) != 1 || requests[0] != "GET "+tc.path {
				t.Fatalf("unexpected requests: %v", requests)
			}
		})
	}
}
func TestPaletteFrozenTargetsAndNoMatchRemainSafe(t *testing.T) {
	m := stackFixture()
	m.openPalette()
	m = paletteType(m, "dmwb")
	m.services.Rows[1].ServiceID = "replacement"
	if items := m.palette.matches(); len(items) != 1 || items[0].Service != "demo-web" {
		t.Fatal("target changed underneath palette")
	}
	m = paletteType(m, "absent")
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if cmd != nil || m.palette == nil || m.journey != "overview" || !strings.Contains(m.View(), "No matching") {
		t.Fatal("empty match dispatched navigation")
	}
	for _, size := range [][2]int{{80, 24}, {40, 8}, {12, 3}} {
		m.width, m.height = size[0], size[1]
		lines := strings.Split(m.View(), "\n")
		if len(lines) > m.height {
			t.Fatal("palette exceeded height")
		}
		for _, line := range lines {
			if ansi.StringWidth(line) > m.width {
				t.Fatal("palette exceeded width")
			}
		}
	}
}
func TestPaletteQueryPreservesLiteralSearchAndEscapesObservedIDs(t *testing.T) {
	m := stackFixture()
	m.journey = "logs"
	m.logSearchDraft = &operatorDraft{Text: "literal"}
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{':'}, Paste: true})
	m = next.(operatorModel)
	if m.palette != nil || !strings.Contains(m.logSearchDraft.Text, ":") {
		t.Fatal("palette stole literal search input")
	}
	m.logSearchDraft = nil
	m.services.Rows[0].ServiceID = "bad\x1b[31m\nservice"
	m.openPalette()
	m.palette.Query = "bad"
	if strings.Contains(m.View(), "\x1b") || strings.Count(m.View(), "\n") >= m.height {
		t.Fatal("untrusted service escaped palette row boundary")
	}
}

func TestPaletteKeyboardSelectionAndUnicodeEditing(t *testing.T) {
	m := stackFixture()
	m.openPalette()
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyDown})
	m = next.(operatorModel)
	if m.palette.Selected != 1 {
		t.Fatal("down did not select next entry")
	}
	next, _ = m.Update(tea.KeyMsg{Type: tea.KeyUp})
	m = next.(operatorModel)
	if m.palette.Selected != 0 {
		t.Fatal("up did not select previous entry")
	}
	m = paletteType(m, "dé")
	next, _ = m.Update(tea.KeyMsg{Type: tea.KeyBackspace})
	m = next.(operatorModel)
	if m.palette.Query != "d" {
		t.Fatal("backspace split Unicode query")
	}
}

func TestPalettePastedKeyNamesRemainQueryText(t *testing.T) {
	for _, text := range []string{"enter", "up", "esc", "ctrl+k", "q", "a", "y"} {
		m := stackFixture()
		m.openPalette()
		next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(text), Paste: true})
		m = next.(operatorModel)
		if cmd != nil || m.palette == nil || m.palette.Query != text || m.journey != "overview" {
			t.Fatalf("pasted %q became a command", text)
		}
	}
	m := stackFixture()
	m = paletteType(m, "ctrl+k")
	if m.palette != nil {
		t.Fatal("pasted key name opened palette")
	}
}

func TestCancellationReviewSurvivesGlobalPalette(t *testing.T) {
	m := dashboardTestModel()
	m.journey = "detail"
	m.ctx = t.Context()
	m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "original", CancellationSupported: true}}
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune{'C'}})
	m = next.(operatorModel)
	if cmd != nil || m.cancelReviewID != "original" {
		t.Fatal("cancel did not request original confirmation")
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlK}, {Type: tea.KeyRunes, Runes: []rune{':'}}} {
		if m.palette != nil {
			next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
			m = next.(operatorModel)
			if m.cancelReviewID != "original" {
				t.Fatal("closing palette discarded cancellation confirmation")
			}
		}
		next, cmd = m.Update(key)
		m = next.(operatorModel)
		if cmd != nil || m.palette == nil || m.cancelReviewID != "original" || m.cancelInFlight {
			t.Fatal("palette bypassed cancellation review")
		}
	}
	m = paletteType(m, "y")
	if m.cancelReviewID != "original" || m.cancelInFlight {
		t.Fatal("palette query confirmed cancellation underneath")
	}
	next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	next, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
	m = next.(operatorModel)
	if cmd != nil || m.cancelReviewID != "" {
		t.Fatal("Esc did not dismiss cancellation without dispatch")
	}
	next, cmd = m.Update(tea.KeyMsg{Type: tea.KeyCtrlK})
	m = next.(operatorModel)
	if cmd != nil || m.palette == nil || m.operation.Operation.OperationID != "original" {
		t.Fatal("read palette failed to preserve original operation")
	}
	m = paletteType(m, "y")
	if m.cancelInFlight || m.cancelReviewID != "" {
		t.Fatal("palette text confirmed cancellation")
	}
}

func TestPaletteHighlightedLabelsPreserveVisibleNavigationText(t *testing.T) {
	t.Setenv("NO_COLOR", "")
	withForcedColor(t, true)
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		m := stackFixture()
		m.width, m.height = size[0], size[1]
		m.openPalette()
		m = paletteType(m, "Security")
		raw := m.View()
		visible := ansi.Strip(raw)
		if !strings.Contains(visible, "> L1 · Admin > Security") || strings.Contains(visible, `\x1b`) {
			t.Fatalf("generated highlight was escaped into label: %s", visible)
		}
		assertScreenBounds(t, raw, m.width, m.height)
	}
}

func TestPaletteGraphIsTheL1StackPeer(t *testing.T) {
	m := stackFixture()
	m.openPalette()
	m = paletteType(m, "gph")
	if len(m.palette.matches()) != 1 || m.palette.matches()[0].Label != "L1 · Stack > Graph" {
		t.Fatal("Graph palette target lost L1 identity")
	}
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if m.navigationLevel() != 1 || m.navigationParent != nil || m.navigationBreadcrumb() != "L1 · Stack > Graph" {
		t.Fatalf("Graph palette navigation: L%d parent=%+v breadcrumb=%q", m.navigationLevel(), m.navigationParent, m.navigationBreadcrumb())
	}
}
