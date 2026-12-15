package ui

import (
	"strings"

	"github.com/charmbracelet/x/ansi"
)

// LogLine contains display-safe text supplied by the read owner. LogView never
// decodes terminal commands, grants read authority or controls a tail cursor.
type LogLine struct{ Time, Stream, Text string }
type LogView struct {
	Rows                            []LogLine
	Selected, Offset, Width, Height int
	Query                           string
	Wrap, Timestamps                bool
	Theme                           Theme
}

// MatchSpans returns byte ranges suitable for slicing the original UTF-8 text.
// Search stays case-sensitive so Unicode case expansion cannot corrupt offsets.
func MatchSpans(text, query string) [][2]int {
	if query == "" {
		return nil
	}
	var spans [][2]int
	for from := 0; from < len(text); {
		i := strings.Index(text[from:], query)
		if i < 0 {
			break
		}
		i += from
		spans = append(spans, [2]int{i, i + len(query)})
		from = i + len(query)
	}
	return spans
}
func (v LogView) highlight(text string) string {
	var out strings.Builder
	from := 0
	for _, span := range MatchSpans(text, v.Query) {
		out.WriteString(text[from:span[0]])
		if v.Theme.Mono {
			out.WriteString(text[span[0]:span[1]])
		} else {
			out.WriteString(v.Theme.Paint(text[span[0]:span[1]], v.Theme.Bg, v.Theme.Warn))
		}
		from = span[1]
	}
	out.WriteString(text[from:])
	return out.String()
}
func (v LogView) Render() []string {
	if v.Width <= 0 || v.Height <= 0 {
		return nil
	}
	out := make([]string, 0, v.Height)
	start := max(0, min(v.Offset, len(v.Rows)))
	if v.Selected >= start && v.Selected < len(v.Rows) {
		used := 0
		for i := start; i < v.Selected; i++ {
			used++
			if v.Wrap {
				prefixWidth := 3 + ansi.StringWidth(v.Rows[i].Stream)
				if v.Timestamps {
					prefixWidth += ansi.StringWidth(v.Rows[i].Time) + 1
				}
				used += strings.Count(ansi.Hardwrap(v.Rows[i].Text, max(1, v.Width-prefixWidth), true), "\n")
			}
			if used >= v.Height {
				start = v.Selected
				break
			}
		}
	}
	for i := start; i < len(v.Rows) && len(out) < v.Height; i++ {
		row := v.Rows[i]
		prefix := "  "
		if i == v.Selected {
			prefix = "> "
		}
		if v.Timestamps {
			prefix += row.Time + " "
		}
		prefix += row.Stream + " "
		text := v.highlight(row.Text)
		width := max(1, v.Width-ansi.StringWidth(prefix))
		if v.Wrap {
			text = ansi.Hardwrap(text, width, true)
		} else {
			text = ansi.Truncate(text, width, "")
		}
		fg := v.Theme.Text
		upper := strings.ToUpper(row.Text)
		if row.Stream == "stderr" || strings.Contains(upper, "ERROR") {
			fg = v.Theme.Danger
		} else if strings.Contains(upper, "WARN") {
			fg = v.Theme.Warn
		}
		bg := v.Theme.Panel
		if i == v.Selected {
			bg = v.Theme.Selection
		}
		for n, part := range strings.Split(text, "\n") {
			if len(out) >= v.Height {
				break
			}
			lead := prefix
			if n > 0 {
				lead = strings.Repeat(" ", ansi.StringWidth(prefix))
			}
			out = append(out, v.Theme.Paint(Fit(lead+part, v.Width), fg, bg))
		}
	}
	for len(out) < v.Height {
		out = append(out, Fit("", v.Width))
	}
	return out
}
