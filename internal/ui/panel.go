package ui

import "strings"

type Panel struct {
	Title         string
	Lines         []string
	Width, Height int
	Theme         Theme
}

func (p Panel) Render() []string {
	if p.Width < 2 || p.Height < 2 {
		return nil
	}
	tl, tr, bl, br, h, v := "╭", "╮", "╰", "╯", "─", "│"
	if p.Theme.ASCII {
		tl, tr, bl, br, h, v = "+", "+", "+", "+", "-", "|"
	}
	title := ""
	if p.Title != "" {
		title = " " + p.Title + " "
	}
	top := tl + strings.ReplaceAll(Fit(title, p.Width-2), " ", h) + tr
	// Keep the title's spaces, use the remaining border cells for the rail.
	if title != "" {
		top = tl + Fit(title, p.Width-2) + tr
	}
	out := []string{p.Theme.Paint(top, p.Theme.Border, p.Theme.Panel)}
	for i := 0; i < p.Height-2; i++ {
		line := ""
		if i < len(p.Lines) {
			line = p.Lines[i]
		}
		out = append(out, p.Theme.Paint(v, p.Theme.Border, p.Theme.Panel)+Fit(line, p.Width-2)+p.Theme.Paint(v, p.Theme.Border, p.Theme.Panel))
	}
	return append(out, p.Theme.Paint(bl+strings.Repeat(h, p.Width-2)+br, p.Theme.Border, p.Theme.Panel))
}
