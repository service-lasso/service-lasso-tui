package ui

import (
	"github.com/charmbracelet/x/ansi"
	"strings"
)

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
	title = ansi.Truncate(title, p.Width-2, "")
	top := tl + title + strings.Repeat(h, max(0, p.Width-2-ansi.StringWidth(title))) + tr
	out := []string{p.Theme.Paint(top, p.Theme.Border, p.Theme.Panel)}
	for i := 0; i < p.Height-2; i++ {
		line := ""
		if i < len(p.Lines) {
			line = p.Lines[i]
		}
		out = append(out, p.Theme.Paint(v, p.Theme.Border, p.Theme.Panel)+p.Theme.Paint(Fit(line, p.Width-2), p.Theme.Text, p.Theme.Panel)+p.Theme.Paint(v, p.Theme.Border, p.Theme.Panel))
	}
	return append(out, p.Theme.Paint(bl+strings.Repeat(h, p.Width-2)+br, p.Theme.Border, p.Theme.Panel))
}
