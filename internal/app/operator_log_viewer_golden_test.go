package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/exp/teatest"
)

func TestLogViewerGoldenFrames(t *testing.T) {
	now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
	for _, theme := range []string{"dark", "light", "mono"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			t.Run(fmt.Sprintf("%s/%dx%d", theme, size[0], size[1]), func(t *testing.T) {
				t.Setenv("NO_COLOR", "")
				if theme == "mono" {
					t.Setenv("NO_COLOR", "1")
				}
				withForcedColor(t, theme != "mono")
				t.Setenv("TERM", "xterm-256color")
				selected := OperatorThemeDark
				if theme == "light" {
					selected = OperatorThemeLight
				}
				if err := SetOperatorTheme(selected); err != nil {
					t.Fatal(err)
				}
				var frames []string
				for _, state := range []string{"tail", "search", "stale", "empty", "denied"} {
					m := logsFollowTestModel()
					m.width, m.height = size[0], size[1]
					m.observationClock = func() time.Time { return now }
					m.logs.Expiry = "2099-12-15T02:00:00.000Z"
					m.row = 20
					m.enterLogViewer()
					m.logs.Rows[20].Text = strings.Repeat("WARN matched payload ", 20) + "終"
					m.logViewer.Query = "matched"
					m.logViewer.Wrap = true
					m.refreshLogMatches()
					m.logViewerMatch(true)
					m.setObservation(m.observationScope(), observationPoll{Observed: now, Displayed: now})
					switch state {
					case "tail":
						m.followLogs = true
					case "search":
						m.logViewer.Search = &operatorDraft{Text: "q?:", Cursor: 3}
					case "stale":
						m.logs.Stale = true
						m.setObservation(m.observationScope(), observationPoll{Observed: now.Add(-5 * time.Second), Displayed: now.Add(-5 * time.Second), Failures: 1, RetentionAllowed: true, Due: now.Add(time.Second)})
					case "empty":
						m.logs.Rows = nil
					case "denied":
						m.errorText = "Log access denied."
						m.setObservation(m.observationScope(), observationPoll{Failures: 1, Due: now.Add(time.Second)})
					}
					frames = append(frames, "=== "+state+" ===\n"+m.View())
				}
				teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(frames, "\n\n")))
			})
		}
	}
}
