package ui

import (
	"reflect"
	"strings"
	"testing"
)

func TestFuzzyLogSpansBoundsAndUnicode(t *testing.T) {
	if got := FuzzyMatchBounds("web server / web server", "ws"); !reflect.DeepEqual(got, [][2]int{{0, 5}, {13, 18}}) {
		t.Fatalf("bounds=%v", got)
	}
	if got := FuzzySpans("Åpp service", "ås"); !reflect.DeepEqual(got, [][2]int{{0, 2}, {5, 6}}) {
		t.Fatalf("spans=%v", got)
	}
	if FuzzyCount("web server", "sw") != 0 || FuzzyCount("test test", "test") != 2 {
		t.Fatal("order/count changed")
	}
}

func TestFuzzyCountDoesNotAllocatePerMatch(t *testing.T) {
	text := strings.Repeat("a", 4096)
	allocations := testing.AllocsPerRun(50, func() {
		if FuzzyCount(text, "A") != 4096 {
			t.Fatal("count")
		}
	})
	if allocations > 1 {
		t.Fatalf("per-match allocation regression: %f allocations", allocations)
	}
}
func BenchmarkFuzzyCount4096(b *testing.B) {
	text := strings.Repeat("a", 4096)
	b.ReportAllocs()
	for i := 0; i < b.N; i++ {
		FuzzyCount(text, "a")
	}
}

func TestFuzzyAdjacentOccurrencesKeepSeparateSpans(t *testing.T) {
	want := [][2]int{{0, 4}, {4, 8}}
	if got := FuzzySpans("WARNWARN", "WARN"); !reflect.DeepEqual(got, want) {
		t.Fatalf("adjacent occurrences merged: %v", got)
	}
	if got := FuzzyMatchBounds("WARNWARN", "WARN"); !reflect.DeepEqual(got, want) {
		t.Fatalf("navigation bounds: %v", got)
	}
}
