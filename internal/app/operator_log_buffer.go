package app

import "github.com/service-lasso/service-lasso-tui/internal/api"

const operatorLogBufferLimit = 10000

type operatorLogBuffer struct {
	Scope operatorPageSelection
	Rows  []api.OperatorLogRow
	Gap   bool
}

// merge accepts only validated rows. Overlap is proven with Core row IDs, never
// message text: equal messages can be distinct events. A moving source window
// without overlap cannot prove continuity and starts a separately labelled tail.
func (b *operatorLogBuffer) merge(scope operatorPageSelection, rows []api.OperatorLogRow) {
	if b.Scope != scope {
		*b = operatorLogBuffer{Scope: scope}
	}
	if len(rows) == 0 {
		b.Gap = len(b.Rows) > 0
		b.Rows = nil
		return
	}
	if len(b.Rows) == 0 {
		b.Rows = append([]api.OperatorLogRow(nil), rows...)
		b.bound()
		return
	}
	b.Rows = append([]api.OperatorLogRow(nil), b.Rows...)
	positions := make(map[string]int, len(b.Rows))
	for i, row := range b.Rows {
		positions[row.RowID] = i
	}
	last := -1
	first := -1
	for i, row := range rows {
		if _, exists := positions[row.RowID]; exists {
			if first < 0 {
				first = i
			}
			last = i
		}
	}
	// The visible replacement window must end its overlap at the old tail and
	// preserve the intervening row order. Otherwise it describes a different
	// segment even if an individual ID happens to be shared.
	continuous := last >= 0 && positions[rows[last].RowID] == len(b.Rows)-1
	if continuous {
		start := positions[rows[first].RowID]
		continuous = first == 0 && last-first+1 == len(b.Rows)-start
		for i := first; continuous && i <= last; i++ {
			continuous = b.Rows[start+i-first].RowID == rows[i].RowID
		}
	}
	if !continuous || rows[len(rows)-1].RunID != b.Rows[len(b.Rows)-1].RunID {
		b.Rows = append([]api.OperatorLogRow(nil), rows...)
		b.Gap = true
		b.bound()
		return
	}
	for _, row := range rows[last+1:] {
		if _, exists := positions[row.RowID]; !exists {
			b.Rows = append(b.Rows, row)
			positions[row.RowID] = len(b.Rows) - 1
		}
	}
	b.bound()
}

func (b *operatorLogBuffer) bound() {
	if len(b.Rows) > operatorLogBufferLimit {
		b.Rows = append([]api.OperatorLogRow(nil), b.Rows[len(b.Rows)-operatorLogBufferLimit:]...)
	}
}
