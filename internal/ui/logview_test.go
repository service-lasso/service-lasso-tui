package ui

import (
	"fmt"
	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/muesli/termenv"
	"reflect"
	"regexp"
	"strings"
	"testing"
)

func TestLogViewUTF8MatchesAndViewport(t *testing.T) {
	if got := MatchSpans("猫 ERROR 猫 ERROR", "ERROR"); !reflect.DeepEqual(got, [][2]int{{4, 9}, {14, 19}}) {
		t.Fatalf("bad byte spans %v", got)
	}
	v := LogView{Rows: []LogLine{{Time: "12:00", Stream: "stderr", Text: strings.Repeat("ERROR 猫 ", 30)}}, Width: 40, Height: 4, Wrap: true, Timestamps: true, Query: "ERROR", Theme: Theme{Mono: true}}
	lines := v.Render()
	if len(lines) != 4 || !strings.Contains(lines[0], "> 12:00 stderr ERROR") {
		t.Fatal(lines)
	}
	for _, line := range lines {
		if ansi.StringWidth(line) > 40 {
			t.Fatal("overflow", line)
		}
	}
}
func BenchmarkLogView10000(b *testing.B) {
	rows := make([]LogLine, 10000)
	for i := range rows {
		rows[i] = LogLine{Time: "12:00:00", Stream: "stdout", Text: fmt.Sprintf("event %d WARN repeated message", i)}
	}
	v := LogView{Rows: rows, Selected: 9999, Offset: 9970, Width: 120, Height: 24, Query: "WARN", Theme: Theme{Mono: true}}
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		v.Render()
	}
}

func TestLogViewHighlightsAcrossWrapBoundary(t *testing.T) {
	previous := lipgloss.ColorProfile()
	lipgloss.SetColorProfile(termenv.TrueColor)
	t.Cleanup(func() { lipgloss.SetColorProfile(previous) })
	v := LogView{Rows: []LogLine{{Stream: "out", Text: "123456MATCHsuffix"}}, Width: 16, Height: 3, Wrap: true, Query: "MATCH", Theme: Theme{Text: "7", Bg: "0", Warn: "3", Panel: "0"}}
	// The first line has ten text columns, so MATCH is split across two lines.
	// Style before wrapping retains the highlight on both visible fragments.
	text := v.highlightPart(v.Rows[0].Text, 0, MatchSpans(v.Rows[0].Text, v.Query))
	if !strings.Contains(ansi.Strip(text), "MATCH") {
		t.Fatal(text)
	}
	lines := v.Render()
	if len(lines) != 3 || !strings.Contains(ansi.Strip(lines[0]), "MATC") || !strings.Contains(ansi.Strip(lines[1]), "Hsuffix") {
		t.Fatal(lines)
	}
	for _, line := range lines[:2] {
		if !regexp.MustCompile("\x1b\\[[0-9;]*43m").MatchString(line) {
			t.Fatalf("wrapped highlight lost warning background: %q", line)
		}
	}
}

func TestLogViewLongPriorRowCannotHideSelection(t *testing.T) {
	v := LogView{Rows: []LogLine{{Stream: "out", Text: strings.Repeat("previous", 100)}, {Stream: "out", Text: "selected"}}, Selected: 1, Width: 20, Height: 3, Wrap: true, Theme: Theme{Mono: true}}
	lines := v.Render()
	if !strings.Contains(lines[0], "> out selected") || len(lines) != 3 {
		t.Fatal(lines)
	}
}

func TestLogViewScrollsToFocusedOccurrence(t *testing.T) {
	for _, wrap := range []bool{false, true} {
		text := strings.Repeat("prefix ", 100) + "TARGET end"
		v := LogView{Rows: []LogLine{{Stream: "out", Text: text}}, Selected: 0, Width: 40, Height: 3, Wrap: wrap, Query: "TARGET", FocusMatch: true, MatchByte: len(text) - len("TARGET end"), Theme: Theme{Mono: true}}
		lines := v.Render()
		if len(lines) != 3 || !strings.Contains(strings.Join(lines, ""), "TARGET") || !strings.HasPrefix(lines[0], "> ") {
			t.Fatal("focused match hidden", wrap, lines)
		}
	}
}

func TestLogViewFocusedCombiningMatchRetainsItsBase(t *testing.T) {
	text := strings.Repeat("prefix ", 40) + "a\u0301 end"
	v := LogView{Rows: []LogLine{{Stream: "out", Text: text}}, Selected: 0, Width: 24, Height: 2, Query: "\u0301", FocusMatch: true, MatchByte: len(text) - len("\u0301 end"), Theme: Theme{Mono: true}}
	if got := strings.Join(v.Render(), ""); !strings.Contains(got, "a\u0301 end") {
		t.Fatal("focused viewport split a grapheme", got)
	}
}

func TestLogViewCaseFoldKeepsOriginalUTF8Offsets(t *testing.T) {
	text := "猫 WARN Kelvin ẞeta Σς"
	for _, test := range []struct{ query, want string }{{"warn", "WARN"}, {"kelvin", "Kelvin"}, {"ßeta", "ẞeta"}} {
		spans := MatchSpans(text, test.query)
		if len(spans) != 1 || text[spans[0][0]:spans[0][1]] != test.want || MatchCount(text, test.query) != 1 {
			t.Fatal("case fold lost source byte range", test, spans)
		}
	}
	if MatchCount(text, "σ") != 2 || len(MatchSpans(text, "σ")) != 2 {
		t.Fatal("Unicode fold cycle lost a match")
	}
	if MatchCount("aaaa", "AA") != 2 {
		t.Fatal("count overlap differs from navigation")
	}
}

func TestLogViewRetainedWrappedSelectedOccurrenceKeepsHighlight(t *testing.T) {
	previous := lipgloss.ColorProfile()
	lipgloss.SetColorProfile(termenv.TrueColor)
	t.Cleanup(func() { lipgloss.SetColorProfile(previous) })
	v := LogView{Rows: []LogLine{{Stream: "out", Text: "123456MATCHsuffix MATCH"}}, Width: 16, Height: 3, Wrap: true, Retained: true, Query: "MATCH", FocusMatch: true, MatchByte: 6, Theme: Theme{Text: "7", Muted: "8", Bg: "0", Warn: "3", Accent: "6", Panel: "0"}}
	lines := v.Render()
	for _, line := range lines[:2] {
		if !regexp.MustCompile("\x1b\\[[0-9;]*46m").MatchString(line) {
			t.Fatalf("retained wrapped selected occurrence lost cyan background: %q", line)
		}
	}
	if !regexp.MustCompile("\x1b\\[[0-9;]*43m").MatchString(lines[1]) {
		t.Fatal("other occurrence lost distinct highlight", lines)
	}
}

func TestFuzzySelectedOccurrenceHighlightRetainedAndNormal(t *testing.T) {
	previous := lipgloss.ColorProfile()
	lipgloss.SetColorProfile(termenv.TrueColor)
	t.Cleanup(func() { lipgloss.SetColorProfile(previous) })
	for _, retained := range []bool{false, true} {
		for _, sample := range []struct {
			text   string
			match  int
			cyan   int
			yellow int
		}{{"WARNWARN", 4, 1, 1}, {"w-a-r-n w-a-r-n", 8, 4, 4}} {
			v := LogView{Rows: []LogLine{{Stream: "out", Text: sample.text}}, Selected: 0, Width: 60, Height: 3, Fuzzy: true, Retained: retained, Query: "WARN", FocusMatch: true, MatchByte: sample.match, Theme: Theme{Text: "7", Muted: "8", Bg: "0", Warn: "3", Accent: "6", Panel: "0"}}
			v.prepareHighlight()
			raw := strings.Join(v.Render(), "\n")
			if got := strings.Count(raw, v.focusPrefix); got != sample.cyan {
				t.Fatalf("retained=%v text=%q selected fragments=%d want%d: %q", retained, sample.text, got, sample.cyan, raw)
			}
			if got := strings.Count(raw, v.matchPrefix); got != sample.yellow {
				t.Fatalf("other occurrence fragments=%d want%d", got, sample.yellow)
			}
		}
	}
}
