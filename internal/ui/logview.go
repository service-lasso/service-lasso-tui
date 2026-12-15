package ui

import (
	"strings"

	"github.com/charmbracelet/x/ansi"
	"github.com/rivo/uniseg"
)

// LogLine contains display-safe text supplied by the read owner. LogView never
// decodes terminal commands, grants read authority or controls a tail cursor.
type LogLine struct{ Time, Stream, Text string }
type LogView struct {
	matchPrefix, matchSuffix, focusPrefix, focusSuffix string
	highlightReady                                     bool
	FocusMatch                                         bool
	MatchByte                                          int
	Rows                                               []LogLine
	Selected, Offset, Width, Height                    int
	Query                                              string
	Wrap, Timestamps                                   bool
	Theme                                              Theme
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
func (v *LogView) prepareHighlight() {
	if v.highlightReady {
		return
	}
	v.highlightReady = true
	if v.Theme.Mono || v.Query == "" {
		return
	}
	v.matchPrefix, v.matchSuffix, _ = strings.Cut(v.Theme.Paint("x", v.Theme.Bg, v.Theme.Warn), "x")
	v.focusPrefix, v.focusSuffix, _ = strings.Cut(v.Theme.Paint("x", v.Theme.Bg, v.Theme.Accent), "x")
}
func (v LogView) highlightPart(text string, offset int, spans [][2]int) string {
	v.prepareHighlight()
	var out strings.Builder
	from := 0
	for _, span := range spans {
		left, right := max(0, span[0]-offset), min(len(text), span[1]-offset)
		if left >= right {
			continue
		}
		out.WriteString(text[from:left])
		if v.Theme.Mono {
			out.WriteString(text[left:right])
		} else {
			prefix, suffix := v.matchPrefix, v.matchSuffix
			if v.FocusMatch && span[0] == v.MatchByte {
				prefix, suffix = v.focusPrefix, v.focusSuffix
			}
			out.WriteString(prefix)
			out.WriteString(text[left:right])
			out.WriteString(suffix)
		}
		from = right
	}
	out.WriteString(text[from:])
	return out.String()
}

func (v LogView) Render() []string {
	if v.Width <= 0 || v.Height <= 0 {
		return nil
	}
	v.prepareHighlight()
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
		text := row.Text
		spans := MatchSpans(text, v.Query)
		byteOffset := 0
		width := max(1, v.Width-ansi.StringWidth(prefix))
		if !v.Wrap && i == v.Selected && v.FocusMatch && v.MatchByte >= 0 && v.MatchByte < len(text) && ansi.StringWidth(text[:v.MatchByte]) >= width {
			byteOffset = logMatchGraphemeStart(text, v.MatchByte)
			text = text[byteOffset:]
		}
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
		selectedStarted := false
		for n, part := range strings.Split(text, "\n") {
			if i == v.Selected && v.FocusMatch && v.Wrap && byteOffset+len(part) <= v.MatchByte {
				byteOffset += len(part)
				if byteOffset < len(row.Text) && row.Text[byteOffset] == '\n' {
					byteOffset++
				}
				continue
			}
			if len(out) >= v.Height {
				break
			}
			lead := prefix
			if n > 0 {
				lead = strings.Repeat(" ", ansi.StringWidth(prefix))
			}
			if i == v.Selected && !selectedStarted {
				lead = "> " + strings.TrimPrefix(lead, "> ")
				if n > 0 {
					lead = "> " + strings.Repeat(" ", max(0, ansi.StringWidth(prefix)-2))
				}
				selectedStarted = true
			}
			painter := v
			if i != v.Selected {
				painter.FocusMatch = false
			}
			out = append(out, v.Theme.Paint(Fit(lead+painter.highlightPart(part, byteOffset, spans), v.Width), fg, bg))
			byteOffset += len(part)
			if byteOffset < len(row.Text) && row.Text[byteOffset] == '\n' {
				byteOffset++
			}
		}
	}
	for len(out) < v.Height {
		out = append(out, Fit("", v.Width))
	}
	return out
}

func logMatchGraphemeStart(text string, offset int) int {
	clusters := uniseg.NewGraphemes(text)
	for clusters.Next() {
		from, to := clusters.Positions()
		if offset < to {
			return from
		}
	}
	return len(text)
}
