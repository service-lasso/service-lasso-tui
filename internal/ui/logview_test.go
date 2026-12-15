package ui

import (
	"fmt"
	"github.com/charmbracelet/x/ansi"
	"reflect"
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
