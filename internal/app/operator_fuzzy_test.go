package app

import (
	"reflect"
	"testing"
)

func TestFuzzyPositionsUnicodeAndOrder(t *testing.T) {
	positions, ok := fuzzyPositions("Åpp service", "åSv")
	if !ok || !reflect.DeepEqual(positions, []int{0, 4, 7}) {
		t.Fatalf("positions=%v match=%v", positions, ok)
	}
	if _, ok := fuzzyPositions("service", "es"); ok {
		t.Fatal("out of order matched")
	}
	rows := []string{"worker", "web server", "database"}
	if got := fuzzyRows(rows, "ws"); !reflect.DeepEqual(got, []int{1}) {
		t.Fatalf("indices=%v", got)
	}
	if got := fuzzyRows(rows, ""); !reflect.DeepEqual(got, []int{0, 1, 2}) {
		t.Fatalf("clear=%v", got)
	}
	if got := fuzzyHighlight("web server", "ws", func(s string) string { return "[" + s + "]" }); got != "[w]eb [s]erver" {
		t.Fatal(got)
	}
}
