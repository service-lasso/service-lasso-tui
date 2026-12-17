package ui

import (
	"strings"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
)

// RailItem is one destination in the L2 service section rail. The rail is a
// presentation component; navigation ownership remains in the caller.
type RailItem struct {
	Key, Label string
	Active     bool
}

// ServiceScreen renders the shared L2 service layout: one-line header, one
// rounded frame with title/badge and section rail, and one-line footer.
type ServiceScreen struct {
	Width, Height int
	Theme         Theme
	Header        string
	Title, Badge  string
	Subtitle      string
	BadgeColor    lipgloss.Color
	Rail          []RailItem
	Content       []string
	FooterGroups  []string
	FooterHelp    string
	FooterLines   []string
	Retained      bool
}

// Reverse applies reverse video while preserving NO_COLOR/mono output.
func (t Theme) Reverse(s string) string {
	if t.Mono {
		return s
	}
	return lipgloss.NewStyle().Reverse(true).Render(s)
}

func (s ServiceScreen) paintBorder(text string) string {
	return s.Theme.Paint(text, s.Theme.Border, s.Theme.Panel)
}

func (s ServiceScreen) glyphs() (tl, tr, bl, br, h, v, junction, marker string) {
	if s.Theme.ASCII {
		return "+", "+", "+", "+", "-", "|", "+", "|"
	}
	return "╭", "╮", "╰", "╯", "─", "│", "┴", "▌"
}

func (s ServiceScreen) renderTop(innerWidth int) string {
	tl, tr, _, _, h, _, _, _ := s.glyphs()
	heading := s.Title
	if s.Subtitle != "" {
		if heading != "" {
			heading += " · " + s.Subtitle
		} else {
			heading = s.Subtitle
		}
	}
	title := ""
	if heading != "" {
		title = " " + heading + " "
	}
	badge := ""
	if s.Badge != "" {
		badge = " " + s.Badge + " "
	}
	if ansi.StringWidth(badge) > innerWidth {
		badge = ""
	}
	maxTitle := max(0, innerWidth-ansi.StringWidth(badge))
	if ansi.StringWidth(title) > maxTitle {
		title = ansi.Truncate(title, maxTitle, "")
	}
	fill := max(0, innerWidth-ansi.StringWidth(title)-ansi.StringWidth(badge))
	out := s.paintBorder(tl)
	if title != "" {
		out += s.Theme.Paint(title, s.Theme.Text, s.Theme.Panel)
	}
	out += s.paintBorder(strings.Repeat(h, fill))
	if badge != "" {
		color := s.BadgeColor
		if color == "" {
			color = s.Theme.Text
		}
		out += s.Theme.Paint(badge, color, s.Theme.Panel)
	}
	return out + s.paintBorder(tr)
}

func (s ServiceScreen) renderFooter(width int) string {
	left := strings.Join(s.FooterGroups, "  ")
	right := s.FooterHelp
	leftWidth := ansi.StringWidth(left)
	rightWidth := ansi.StringWidth(right)
	if leftWidth+rightWidth+1 > width {
		room := max(0, width-rightWidth-1)
		left = ansi.Truncate(left, room, "")
		leftWidth = ansi.StringWidth(left)
	}
	gap := width - leftWidth - rightWidth
	if gap < 1 && right != "" {
		gap = 1
	}
	line := left + strings.Repeat(" ", max(0, gap)) + right
	line = Fit(line, width)
	return s.Theme.Paint(line, s.Theme.Text, s.Theme.Bg)
}

func railWindow(items []RailItem, height int) (int, int) {
	if height <= 0 || len(items) <= height {
		return 0, len(items)
	}
	active := 0
	for i, item := range items {
		if item.Active {
			active = i
			break
		}
	}
	start := active - height + 1
	if start < 0 {
		start = 0
	}
	if start+height > len(items) {
		start = len(items) - height
	}
	if start < 0 {
		start = 0
	}
	return start, min(len(items), start+height)
}

// Render returns exactly Height lines when dimensions are positive.
func (s ServiceScreen) Render() []string {
	if s.Width <= 0 || s.Height <= 0 {
		return nil
	}
	_, _, bl, br, h, v, junction, marker := s.glyphs()
	if s.Height == 1 {
		if len(s.Content) > 0 && strings.TrimSpace(ansi.Strip(s.Content[0])) != "" {
			return []string{Fit(s.Content[0], s.Width)}
		}
		return []string{Fit(s.Header, s.Width)}
	}
	header := Fit(s.Header, s.Width)
	footers := []string{s.renderFooter(s.Width)}
	if len(s.FooterLines) > 0 {
		footers = make([]string, len(s.FooterLines))
		for i, line := range s.FooterLines {
			footers[i] = s.Theme.Paint(Fit(line, s.Width), s.Theme.Text, s.Theme.Bg)
		}
	}
	lines := make([]string, 0, s.Height)
	lines = append(lines, header)
	frameHeight := s.Height - 1 - len(footers)
	if frameHeight < 2 {
		if frameHeight == 1 && len(s.Content) > 0 {
			lines = append(lines, Fit(s.Content[0], s.Width))
		}
		lines = append(lines, footers...)
		if len(lines) > s.Height {
			lines = lines[:s.Height]
		}
		for len(lines) < s.Height {
			lines = append(lines, strings.Repeat(" ", s.Width))
		}
		return lines
	}
	innerWidth := s.Width - 2
	innerHeight := frameHeight - 2
	lines = append(lines, s.renderTop(innerWidth))

	railWidth := 0
	if len(s.Rail) > 0 {
		railWidth = min(14, max(0, innerWidth-1))
	}
	contentWidth := max(0, innerWidth-railWidth)
	if railWidth > 0 {
		contentWidth = max(0, innerWidth-railWidth-1)
	}
	start, end := railWindow(s.Rail, innerHeight)
	for row := 0; row < innerHeight; row++ {
		rail := ""
		if railWidth > 0 {
			if start+row < end {
				item := s.Rail[start+row]
				prefix := " "
				if item.Active {
					prefix = marker
				}
				label := prefix + item.Key + " " + item.Label
				label = Fit(ansi.Truncate(label, railWidth, ""), railWidth)
				if item.Active {
					rail = s.Theme.Reverse(s.Theme.Paint(label, s.Theme.Text, s.Theme.Selection))
				} else {
					rail = s.Theme.Paint(label, s.Theme.Text, s.Theme.Panel)
				}
			} else {
				rail = s.Theme.Paint(strings.Repeat(" ", railWidth), s.Theme.Text, s.Theme.Panel)
			}
		}
		content := ""
		if row < len(s.Content) {
			content = s.Content[row]
		}
		if s.Retained {
			content = s.Theme.Paint(ansi.Strip(content), s.Theme.Muted, s.Theme.Bg)
		}
		content = Fit(content, contentWidth)
		var line string
		if railWidth > 0 {
			line = s.paintBorder(v) + rail + s.paintBorder(v) + content + s.paintBorder(v)
		} else {
			line = s.paintBorder(v) + content + s.paintBorder(v)
		}
		lines = append(lines, line)
	}
	bottom := bl + strings.Repeat(h, innerWidth) + br
	if railWidth > 0 {
		bottom = bl + strings.Repeat(h, railWidth) + junction + strings.Repeat(h, contentWidth) + br
	}
	lines = append(lines, s.paintBorder(bottom))
	lines = append(lines, footers...)
	if len(lines) > s.Height {
		lines = lines[:s.Height]
	}
	for len(lines) < s.Height {
		lines = append(lines, strings.Repeat(" ", s.Width))
	}
	return lines
}
