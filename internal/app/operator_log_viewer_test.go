package app

import (
	"bytes"
	"encoding/base64"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func logViewerRune(s string) tea.KeyMsg { return tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(s)} }
func TestLogViewerControlsAndLiteralSearch(t *testing.T) {
	m := logsViewTestModel()
	m.row, m.scroll = 4, 2
	m.enterLogViewer()
	m.logViewerKey(logViewerRune("w"))
	m.logViewerKey(logViewerRune("T"))
	if !m.logViewer.Wrap || !m.logViewer.HideTime {
		t.Fatal("toggles ignored")
	}
	m.logViewerKey(logViewerRune("/"))
	m.logViewerKey(logViewerRune("q?:"))
	if m.logViewer.Search.Text != "q?:" {
		t.Fatal("search consumed globals")
	}
	m.logViewerKey(tea.KeyMsg{Type: tea.KeyEsc})
	if !m.logViewer.Active || m.logViewer.Search != nil {
		t.Fatal("search escaped its viewer")
	}
	m.logViewer.Query = "row 10"
	m.logViewerMatch(true)
	if m.row != 10 {
		t.Fatal("next match", m.row)
	}
	m.logViewerKey(tea.KeyMsg{Type: tea.KeyEsc})
	if m.logViewer.Active || m.row != 4 || m.scroll != 2 {
		t.Fatal("viewer failed exact L2 restoration")
	}
}
func TestLogViewerTopTailAndForeignRows(t *testing.T) {
	m := logsViewTestModel()
	m.enterLogViewer()
	m.logViewerKey(logViewerRune("g"))
	if m.row != 0 || m.followLogs {
		t.Fatal("top did not pause")
	}
	m.logViewerKey(logViewerRune("G"))
	if !m.followLogs || m.row != len(m.logs.Rows)-1 {
		t.Fatal("tail did not resume")
	}
	m.service = "foreign"
	if len(m.logViewerRows()) != 0 {
		t.Fatal("foreign rows became copyable")
	}
}
func TestClipboardWritesOnlyEncodedSanitizedLine(t *testing.T) {
	var out bytes.Buffer
	command := operatorClipboardWrite{Text: operatorText("literal\x1b[31m\nmessage")}
	command.SetStdout(&out)
	if err := command.Run(); err != nil {
		t.Fatal(err)
	}
	text := out.String()
	encoded := strings.TrimSuffix(strings.TrimPrefix(text, "\x1b]52;c;"), "\a")
	decoded, err := base64.StdEncoding.DecodeString(encoded)
	if err != nil || string(decoded) != command.Text || bytes.Contains(decoded, []byte{27}) {
		t.Fatal("unsafe clipboard output", out.String())
	}
	m := logsViewTestModel()
	m.logs.Rows = []api.OperatorLogRow{{Text: "permitted"}}
	m.logs.Stale = true
	if cmd := m.logViewerKey(logViewerRune("y")); cmd != nil {
		t.Fatal("stale line copied")
	}
}
