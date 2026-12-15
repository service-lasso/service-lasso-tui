package ui

import (
	"sort"
	"strings"
)

type Column struct {
	Name  string
	Width int
}
type Table struct {
	Columns                  []Column
	Rows                     [][]string
	Selected, Offset, Height int
	Width                    int
	Loading, Stale           bool
	Error                    string
	Sort                     string
	Descending               bool
	Theme                    Theme
}

func (t Table) row(cells []string) string {
	parts := []string{}
	for i, c := range t.Columns {
		s := ""
		if i < len(cells) {
			s = cells[i]
		}
		parts = append(parts, Fit(s, max(1, c.Width)))
	}
	return Fit(strings.Join(parts, " "), max(0, t.Width-2))
}
func (t Table) Render() []string {
	if t.Height <= 0 || t.Width <= 0 {
		return nil
	}
	order := make([]int, len(t.Rows))
	for i := range order {
		order[i] = i
	}
	sortColumn := -1
	for i, c := range t.Columns {
		if c.Name == t.Sort && t.Sort != "" {
			sortColumn = i
		}
	}
	if sortColumn >= 0 {
		cell := func(row int) string {
			if sortColumn < len(t.Rows[row]) {
				return t.Rows[row][sortColumn]
			}
			return ""
		}
		sort.SliceStable(order, func(i, j int) bool {
			a, b := cell(order[i]), cell(order[j])
			if t.Descending {
				return a > b
			}
			return a < b
		})
	}
	selected := -1
	for i, row := range order {
		if row == t.Selected {
			selected = i
			break
		}
	}
	names := []string{}
	for _, c := range t.Columns {
		name := c.Name
		if c.Name == t.Sort {
			glyph := "↑"
			if t.Descending {
				glyph = "↓"
			}
			if t.Theme.ASCII {
				glyph = "^"
				if t.Descending {
					glyph = "v"
				}
			}
			name += " " + glyph
		}
		names = append(names, name)
	}
	out := []string{t.Theme.Paint("  "+t.row(names), t.Theme.Muted, t.Theme.Panel)}
	if t.Error != "" {
		out = append(out, "Error: "+t.Error)
	}
	if t.Stale {
		out = append(out, "Stale · retained observation")
	}
	if t.Loading {
		out = append(out, "Loading...")
	}
	if t.Height == 1 && len(out) > 1 {
		return []string{Fit(out[1], t.Width)}
	}

	if len(t.Rows) == 0 && !t.Loading {
		out = append(out, "No rows to display.")
	}
	budget := max(0, t.Height-len(out))
	start := max(0, min(t.Offset, len(t.Rows)))
	if selected >= start+budget && budget > 0 {
		start = selected - budget + 1
	}
	if selected >= 0 && selected < start {
		start = selected
	}
	for i := start; i < len(t.Rows) && len(out) < t.Height; i++ {
		prefix := "  "
		if order[i] == t.Selected {
			prefix = "> "
		}
		row := prefix + t.row(t.Rows[order[i]])
		if order[i] == t.Selected {
			row = t.Theme.Paint(row, t.Theme.Accent, t.Theme.Selection)
		}
		out = append(out, Fit(row, t.Width))
	}
	if len(out) > t.Height {
		out = out[:t.Height]
	}
	for i := range out {
		out[i] = Fit(out[i], t.Width)
	}
	return out
}
