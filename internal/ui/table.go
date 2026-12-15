package ui

import "strings"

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
	return Fit(strings.Join(parts, " "), t.Width)
}
func (t Table) Render() []string {
	names := []string{}
	for _, c := range t.Columns {
		names = append(names, c.Name)
	}
	out := []string{t.Theme.Paint(t.row(names), t.Theme.Muted, t.Theme.Panel)}
	if t.Loading {
		out = append(out, "Loading...")
	}
	if t.Stale {
		out = append(out, "Stale · retained observation")
	}
	if t.Error != "" {
		out = append(out, "Error: "+t.Error)
	}
	if len(t.Rows) == 0 && !t.Loading {
		out = append(out, "No rows to display.")
	}
	budget := max(0, t.Height-len(out))
	start := max(0, min(t.Offset, len(t.Rows)))
	if t.Selected >= start+budget && budget > 0 {
		start = t.Selected - budget + 1
	}
	if t.Selected < start {
		start = max(0, t.Selected)
	}
	for i := start; i < len(t.Rows) && len(out) < t.Height; i++ {
		prefix := "  "
		if i == t.Selected {
			prefix = "> "
		}
		row := prefix + t.row(t.Rows[i])
		if i == t.Selected {
			row = t.Theme.Paint(row, t.Theme.Accent, t.Theme.Selection)
		}
		out = append(out, Fit(row, t.Width))
	}
	for i := range out {
		out[i] = Fit(out[i], t.Width)
	}
	return out
}
