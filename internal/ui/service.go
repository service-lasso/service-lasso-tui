package ui

import (
	"strings"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
)

// RailItem is one destination in a section rail. The rail is a presentation
// component; navigation ownership remains in the caller.
type RailItem struct {
	Key, Label string
	Active     bool
	Cursor     bool
	// Raw renders Label without injecting Key, and NoMarker suppresses the
	// active rail marker for nested subview rows. Bold emphasizes an active
	// top-level destination when RailPlain is enabled.
	Raw      bool
	NoMarker bool
	Bold     bool
}

// FooterHint is one key/label hint rendered on a single-line footer. Keys use
// the theme accent and bold weight while labels stay default text.
type FooterHint struct {
	Key, Label string
}

// ServiceSeparator draws a titled section divider inside the main content area.
type ServiceSeparator struct {
	Title   string
	Focused bool
}

// ServiceScreen renders the shared framed layout: one-line header, one rounded
// frame with title/badge and section rail, and one-line footer. L1 Stack extends
// it with top-border section headings, plain rail styling and stacked sections.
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

	// Shared extensions used by the L1 screen chrome.
	RailWidth       int
	RailPlain       bool
	PlainInterior   bool
	TopLeft         string
	TopRight        string
	TopLeftFocused  bool
	TopRightFocused bool
	Separators      map[int]ServiceSeparator
	FooterHints     []FooterHint
	FooterHelpHint  *FooterHint
	FooterInset     int
	Notice          []string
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

func (s ServiceScreen) paintBorderColor(text string, fg lipgloss.Color) string {
	return s.Theme.Paint(text, fg, s.Theme.Panel)
}

func (s ServiceScreen) paintPanel(text string, fg lipgloss.Color, bold bool) string {
	if s.Theme.Mono {
		return text
	}
	style := lipgloss.NewStyle().Foreground(fg).Background(s.Theme.Panel)
	if bold {
		style = style.Bold(true)
	}
	return style.Render(text)
}

func (s ServiceScreen) paintInterior(text string, fg lipgloss.Color, bold bool) string {
	if s.Theme.Mono {
		return text
	}
	style := lipgloss.NewStyle().Foreground(fg)
	if bold {
		style = style.Bold(true)
	}
	return style.Render(text)
}

func (s ServiceScreen) paintCanvas(text string, fg lipgloss.Color, bold bool) string {
	if s.Theme.Mono {
		return text
	}
	style := lipgloss.NewStyle().Foreground(fg).Background(s.Theme.Bg)
	if bold {
		style = style.Bold(true)
	}
	return style.Render(text)
}

func (s ServiceScreen) glyphs() (tl, tr, bl, br, h, v, junction, marker string) {
	if s.Theme.ASCII {
		return "+", "+", "+", "+", "-", "|", "+", "|"
	}
	return "╭", "╮", "╰", "╯", "─", "│", "┴", "▌"
}

func (s ServiceScreen) topJunction() string {
	if s.Theme.ASCII {
		return "+"
	}
	return "┬"
}

func (s ServiceScreen) leftTee() string {
	if s.Theme.ASCII {
		return "+"
	}
	return "├"
}

func (s ServiceScreen) rightTee() string {
	if s.Theme.ASCII {
		return "+"
	}
	return "┤"
}

func (s ServiceScreen) borderHeading(width int, title string, borderColor, titleColor lipgloss.Color, bold bool) string {
	_, _, _, _, h, _, _, _ := s.glyphs()
	if width <= 0 {
		return ""
	}
	if title == "" || width < 4 {
		return s.paintBorderColor(strings.Repeat(h, width), borderColor)
	}
	title = ansi.Truncate(title, max(0, width-3), "")
	if title == "" {
		return s.paintBorderColor(strings.Repeat(h, width), borderColor)
	}
	lead := s.paintBorderColor(h+" ", borderColor)
	body := s.paintPanel(title, titleColor, bold)
	trailer := s.paintBorderColor(" ", borderColor)
	fill := max(0, width-ansi.StringWidth(h+" "+title+" "))
	return lead + body + trailer + s.paintBorderColor(strings.Repeat(h, fill), borderColor)
}

func (s ServiceScreen) renderTop(innerWidth, railWidth int) string {
	tl, tr, _, _, h, _, _, _ := s.glyphs()
	if s.TopLeft != "" || s.TopRight != "" {
		rightWidth := max(0, innerWidth-railWidth-1)
		leftBorder, leftTitle := s.Theme.Border, s.Theme.Muted
		rightBorder, rightTitle := s.Theme.Border, s.Theme.Muted
		if s.TopLeftFocused {
			leftBorder, leftTitle = s.Theme.Accent, s.Theme.Accent
			rightBorder, rightTitle = s.Theme.Border, s.Theme.Muted
		}
		if s.TopRightFocused {
			rightBorder, rightTitle = s.Theme.Accent, s.Theme.Accent
		}
		if railWidth <= 0 {
			segment := s.borderHeading(innerWidth, s.TopRight, rightBorder, rightTitle, s.TopRightFocused || s.TopLeftFocused)
			outTL := s.paintBorder(tl)
			if s.TopLeftFocused {
				outTL = s.paintBorderColor(tl, s.Theme.Accent)
			}
			return outTL + segment + s.paintBorder(tr)
		}
		left := s.borderHeading(railWidth, s.TopLeft, leftBorder, leftTitle, true)
		right := s.borderHeading(rightWidth, s.TopRight, rightBorder, rightTitle, true)
		outTL := s.paintBorder(tl)
		if s.TopLeftFocused {
			outTL = s.paintBorderColor(tl, s.Theme.Accent)
		}
		junction := s.paintBorderColor(s.topJunction(), rightBorder)
		if s.TopLeftFocused {
			junction = s.paintBorderColor(s.topJunction(), s.Theme.Accent)
		}
		return outTL + left + junction + right + s.paintBorder(tr)
	}
	heading := s.Title
	if s.Subtitle != "" {
		if heading != "" {
			heading += " · " + s.Subtitle
		} else {
			heading = s.Subtitle
		}
	}
	titleColor := s.Theme.Text
	if !s.TopLeftFocused && railWidth > 0 {
		titleColor = s.Theme.Accent
	}
	title := ""
	if heading != "" {
		title = " " + heading + " "
	}
	badge := ""
	if s.Badge != "" {
		badge = " " + s.Badge + " "
	}
	if railWidth > 0 {
		contentWidth := max(0, innerWidth-railWidth-1)
		leftBorder, leftTitle := s.Theme.Border, s.Theme.Muted
		rightBorder := s.Theme.Border
		if s.TopLeftFocused {
			leftBorder, leftTitle = s.Theme.Accent, s.Theme.Accent
			titleColor = s.Theme.Text
		} else {
			rightBorder = s.Theme.Accent
			titleColor = s.Theme.Accent
		}
		left := s.borderHeading(railWidth, "Sections", leftBorder, leftTitle, true)
		if ansi.StringWidth(badge) > contentWidth {
			badge = ""
		}
		maxTitle := max(0, contentWidth-ansi.StringWidth(badge))
		if ansi.StringWidth(title) > maxTitle {
			title = ansi.Truncate(title, maxTitle, "")
		}
		fill := max(0, contentWidth-ansi.StringWidth(title)-ansi.StringWidth(badge))
		right := ""
		if title != "" {
			if !s.TopLeftFocused {
				right += s.paintPanel(title, titleColor, true)
			} else {
				right += s.Theme.Paint(title, titleColor, s.Theme.Panel)
			}
		}
		right += s.paintBorderColor(strings.Repeat(h, fill), rightBorder)
		if badge != "" {
			color := s.BadgeColor
			if color == "" {
				color = s.Theme.Text
			}
			right += s.Theme.Paint(badge, color, s.Theme.Panel)
		}
		outTL := s.paintBorder(tl)
		junctionColor := s.Theme.Accent
		if s.TopLeftFocused {
			outTL = s.paintBorderColor(tl, s.Theme.Accent)
			junctionColor = s.Theme.Accent
		} else {
			outTL = s.paintBorder(tl)
			junctionColor = s.Theme.Accent
		}
		return outTL + left + s.paintBorderColor(s.topJunction(), junctionColor) + right + s.paintBorder(tr)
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
		out += s.Theme.Paint(title, titleColor, s.Theme.Panel)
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
	if len(s.FooterHints) > 0 || s.FooterHelpHint != nil {
		return s.renderFooterHints(width)
	}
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

func hintPlain(h FooterHint) string {
	switch {
	case h.Key == "":
		return h.Label
	case h.Label == "":
		return h.Key
	default:
		return h.Key + " " + h.Label
	}
}

func (s ServiceScreen) paintHint(h FooterHint) string {
	if s.Theme.Mono {
		return hintPlain(h)
	}
	keyStyle := lipgloss.NewStyle().Foreground(s.Theme.Accent).Background(s.Theme.Bg).Bold(true)
	labelStyle := lipgloss.NewStyle().Foreground(s.Theme.Text).Background(s.Theme.Bg)
	if h.Key == "" {
		return labelStyle.Render(h.Label)
	}
	out := keyStyle.Render(h.Key)
	if h.Label != "" {
		out += labelStyle.Render(" " + h.Label)
	}
	return out
}

func (s ServiceScreen) renderFooterHints(width int) string {
	hints := append([]FooterHint(nil), s.FooterHints...)
	inset := max(0, s.FooterInset)
	helpWidth := 0
	if s.FooterHelpHint != nil {
		helpWidth = ansi.StringWidth(hintPlain(*s.FooterHelpHint))
	}
	leftWidth := func(items []FooterHint) int {
		total := 0
		for i, item := range items {
			if i > 0 {
				total += 2
			}
			total += ansi.StringWidth(hintPlain(item))
		}
		return total
	}
	protected := func(hint FooterHint) bool {
		return hint.Key == "Tab" && hint.Label == "panels" || hint.Key == ":" && hint.Label == "palette"
	}
	for len(hints) > 0 && inset+leftWidth(hints)+2+helpWidth+inset > width {
		drop := -1
		for i := len(hints) - 1; i >= 0; i-- {
			if !protected(hints[i]) {
				drop = i
				break
			}
		}
		if drop < 0 {
			break
		}
		hints = append(hints[:drop], hints[drop+1:]...)
	}
	left := leftWidth(hints)
	gap := width - inset - left - helpWidth - inset
	if gap < 0 {
		gap = 0
	}
	bgSpace := func(n int) string {
		if n <= 0 {
			return ""
		}
		return s.Theme.Paint(strings.Repeat(" ", n), s.Theme.Text, s.Theme.Bg)
	}
	out := bgSpace(inset)
	for i, item := range hints {
		if i > 0 {
			out += bgSpace(2)
		}
		out += s.paintHint(item)
	}
	if s.FooterHelpHint != nil {
		out += bgSpace(gap)
		out += s.paintHint(*s.FooterHelpHint)
	} else {
		out += bgSpace(gap + helpWidth)
	}
	out += bgSpace(inset)
	if ansi.StringWidth(out) > width {
		out = ansi.Truncate(out, width, "")
	}
	return out
}

func railWindow(items []RailItem, height int) (int, int) {
	if height <= 0 || len(items) <= height {
		return 0, len(items)
	}
	active := 0
	cursor := -1
	for i, item := range items {
		if item.Cursor {
			cursor = i
			break
		}
		if item.Active && cursor < 0 {
			active = i
		}
	}
	target := active
	if cursor >= 0 {
		target = cursor
	}
	start := target - height + 1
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

func (s ServiceScreen) renderRailItem(item RailItem, railWidth int) string {
	_, _, _, _, _, _, _, marker := s.glyphs()
	if railWidth <= 0 {
		return ""
	}
	if item.Raw {
		prefix := " "
		if item.Active && !item.NoMarker {
			prefix = marker
		}
		rest := ansi.Truncate(item.Label, max(0, railWidth-1), "")
		if item.Cursor {
			label := Fit(prefix+rest, railWidth)
			return s.Theme.Reverse(s.Theme.Paint(label, s.Theme.Text, s.Theme.Selection))
		}
		if s.RailPlain {
			paint := s.paintPanel
			if s.PlainInterior {
				paint = s.paintInterior
			}
			if item.Active {
				out := paint(prefix, s.Theme.Accent, false)
				out += paint(rest, s.Theme.Accent, item.Bold)
				out += paint(strings.Repeat(" ", max(0, railWidth-1-ansi.StringWidth(rest))), s.Theme.Accent, false)
				return out
			}
			label := Fit(prefix+rest, railWidth)
			return paint(label, s.Theme.Muted, false)
		}
		label := Fit(prefix+rest, railWidth)
		if item.Active {
			return s.Theme.Reverse(s.Theme.Paint(label, s.Theme.Text, s.Theme.Selection))
		}
		return s.Theme.Paint(label, s.Theme.Text, s.Theme.Panel)
	}
	prefix := " "
	if item.Active {
		prefix = marker
	}
	label := prefix + item.Key + " " + item.Label
	label = Fit(ansi.Truncate(label, railWidth, ""), railWidth)
	if item.Cursor {
		return s.Theme.Reverse(s.Theme.Paint(label, s.Theme.Text, s.Theme.Selection))
	}
	if item.Active {
		if s.RailPlain {
			paint := s.paintPanel
			if s.PlainInterior {
				paint = s.paintInterior
			}
			trimmed := strings.TrimPrefix(label, marker)
			out := paint(marker, s.Theme.Accent, false)
			out += paint(trimmed, s.Theme.Accent, item.Bold)
			return out
		}
		return s.Theme.Reverse(s.Theme.Paint(label, s.Theme.Text, s.Theme.Selection))
	}
	if s.RailPlain {
		if s.PlainInterior {
			return s.paintInterior(label, s.Theme.Muted, false)
		}
		return s.paintPanel(label, s.Theme.Muted, false)
	}
	return s.Theme.Paint(label, s.Theme.Text, s.Theme.Panel)
}

func (s ServiceScreen) renderSeparator(width int, spec ServiceSeparator) string {
	_, _, _, _, h, _, _, _ := s.glyphs()
	border := s.Theme.Border
	titleColor := s.Theme.Muted
	if spec.Focused {
		border = s.Theme.Accent
		titleColor = s.Theme.Accent
	}
	paintRule := s.paintBorderColor
	paintTitle := s.paintPanel
	if s.PlainInterior {
		paintRule = func(text string, fg lipgloss.Color) string { return s.paintInterior(text, fg, false) }
		paintTitle = s.paintInterior
	}
	segment := ""
	if width > 0 {
		title := ""
		if spec.Title != "" && width >= 4 {
			title = ansi.Truncate(spec.Title, width-3, "")
		}
		if title == "" {
			segment = paintRule(strings.Repeat(h, width), border)
		} else {
			lead := paintRule(h+" ", border)
			body := paintTitle(title, titleColor, true)
			trailer := paintRule(" ", border)
			fill := max(0, width-ansi.StringWidth(h+" "+title+" "))
			segment = lead + body + trailer + paintRule(strings.Repeat(h, fill), border)
		}
	}
	return paintRule(s.leftTee(), border) + segment + paintRule(s.rightTee(), border)
}

// Render returns exactly Height lines when dimensions are positive.
func (s ServiceScreen) Render() []string {
	if s.Width <= 0 || s.Height <= 0 {
		return nil
	}
	_, _, bl, br, h, v, junction, _ := s.glyphs()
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
	notices := make([]string, 0, len(s.Notice))
	for _, line := range s.Notice {
		notices = append(notices, Fit(line, s.Width))
	}
	lines := make([]string, 0, s.Height)
	lines = append(lines, header)
	frameHeight := s.Height - 1 - len(footers) - len(notices)
	if frameHeight < 2 {
		if frameHeight == 1 && len(s.Content) > 0 {
			lines = append(lines, Fit(s.Content[0], s.Width))
		}
		lines = append(lines, notices...)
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
	railWidth := 0
	if len(s.Rail) > 0 {
		railWidth = min(14, max(0, innerWidth-1))
		if s.RailWidth > 0 {
			railWidth = min(s.RailWidth, max(0, innerWidth-1))
		}
	}
	lines = append(lines, s.renderTop(innerWidth, railWidth))

	contentWidth := max(0, innerWidth-railWidth)
	if railWidth > 0 {
		contentWidth = max(0, innerWidth-railWidth-1)
	}
	divider := s.paintBorder(v)
	if s.TopLeftFocused && railWidth > 0 {
		divider = s.paintBorderColor(v, s.Theme.Accent)
	}
	start, end := railWindow(s.Rail, innerHeight)
	for row := 0; row < innerHeight; row++ {
		rail := ""
		if railWidth > 0 {
			if start+row < end {
				rail = s.renderRailItem(s.Rail[start+row], railWidth)
			} else {
				rail = s.Theme.Paint(strings.Repeat(" ", railWidth), s.Theme.Text, s.Theme.Panel)
			}
		}
		if spec, ok := s.Separators[row]; ok {
			if railWidth > 0 {
				lines = append(lines, s.paintBorder(v)+rail+s.renderSeparator(contentWidth, spec))
			} else {
				lines = append(lines, s.renderSeparator(innerWidth, spec))
			}
			continue
		}
		content := ""
		if row < len(s.Content) {
			content = s.Content[row]
		}
		if s.Retained {
			content = s.Theme.Paint(ansi.Strip(content), s.Theme.Muted, s.Theme.Bg)
		}
		if s.PlainInterior {
			content = Fit(content, contentWidth)
		} else {
			content = ansi.Truncate(content, contentWidth, "")
			if pad := contentWidth - ansi.StringWidth(content); pad > 0 {
				content += s.Theme.Paint(strings.Repeat(" ", pad), s.Theme.Text, s.Theme.Panel)
			}
		}
		var line string
		if railWidth > 0 {
			line = s.paintBorder(v) + rail + divider + content + s.paintBorder(v)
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
	lines = append(lines, notices...)
	lines = append(lines, footers...)
	if len(lines) > s.Height {
		lines = lines[:s.Height]
	}
	for len(lines) < s.Height {
		lines = append(lines, strings.Repeat(" ", s.Width))
	}
	return lines
}
