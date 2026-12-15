package app

import (
	"fmt"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"testing"
)

func logBufferRows(start, end int) []api.OperatorLogRow {
	rows := make([]api.OperatorLogRow, 0, end-start)
	for i := start; i < end; i++ {
		rows = append(rows, api.OperatorLogRow{RowID: fmt.Sprint(i), RunID: "run", Text: "repeated message"})
	}
	return rows
}
func TestLogBufferIdentityOverlapAndBound(t *testing.T) {
	var b operatorLogBuffer
	scope := operatorPageSelection{Service: "a"}
	b.merge(scope, logBufferRows(0, 50))
	b.merge(scope, logBufferRows(25, 75))
	if len(b.Rows) != 75 || b.Gap {
		t.Fatal("overlap did not append distinct repeated messages")
	}
	b.merge(scope, logBufferRows(25, 75))
	if len(b.Rows) != 75 {
		t.Fatal("same receipt replayed rows")
	}
	for i := 75; i < 10200; i += 25 {
		b.merge(scope, logBufferRows(i-1, i+25))
	}
	if len(b.Rows) != operatorLogBufferLimit {
		t.Fatal("ring exceeded or lost bound")
	}
}
func TestLogBufferGapAndScope(t *testing.T) {
	var b operatorLogBuffer
	scope := operatorPageSelection{Service: "a"}
	b.merge(scope, logBufferRows(0, 50))
	b.merge(scope, logBufferRows(100, 150))
	if !b.Gap || len(b.Rows) != 50 || b.Rows[0].RowID != "100" {
		t.Fatal("disjoint window hid continuity gap")
	}
	b.merge(operatorPageSelection{Service: "b"}, logBufferRows(0, 10))
	if b.Gap || len(b.Rows) != 10 {
		t.Fatal("scope borrowed prior rows")
	}
	changed := logBufferRows(9, 20)
	for i := range changed {
		changed[i].RunID = "new"
	}
	b.merge(b.Scope, changed)
	if !b.Gap || len(b.Rows) != 11 {
		t.Fatal("run replacement hid reset")
	}
}

func TestLogBufferUnorderedOverlapCannotProveAppend(t *testing.T) {
	var b operatorLogBuffer
	scope := operatorPageSelection{Service: "a"}
	b.merge(scope, logBufferRows(0, 4))
	b.merge(scope, []api.OperatorLogRow{{RowID: "2", RunID: "run"}, {RowID: "1", RunID: "run"}, {RowID: "3", RunID: "run"}, {RowID: "4", RunID: "run"}})
	if !b.Gap || len(b.Rows) != 4 {
		t.Fatal("unordered intersection claimed continuity")
	}
	b.merge(scope, nil)
	if len(b.Rows) != 0 || !b.Gap {
		t.Fatal("empty replacement retained an unknown old source")
	}
}
