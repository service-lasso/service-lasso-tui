package ui

import (
	"fmt"
	"sort"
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

func (s ServiceScreen) activeDot() string {
	if s.Theme.ASCII {
		return "* "
	}
	return "● "
}

func (s ServiceScreen) activeTitle(title string, focused bool) string {
	if focused && title != "" {
		return s.activeDot() + title
	}
	return title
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

func (s ServiceScreen) borderHeadingBadge(width int, title, badge string, borderColor, titleColor, badgeColor lipgloss.Color, bold bool) string {
	if width <= 0 {
		return ""
	}
	badgeText := ""
	if badge != "" {
		badgeText = " " + badge + " "
	}
	if badgeText != "" {
		badgeWidth := ansi.StringWidth(badgeText)
		if badgeWidth+1 <= width {
			if badgeColor == "" {
				badgeColor = s.Theme.Text
			}
			return s.borderHeading(width-badgeWidth, title, borderColor, titleColor, bold) +
				s.paintPanel(badgeText, badgeColor, false)
		}
	}
	return s.borderHeading(width, title, borderColor, titleColor, bold)
}

func (s ServiceScreen) bottomRailSegment(railWidth, start, end, total int, borderColor lipgloss.Color) string {
	_, _, _, _, h, _, _, _ := s.glyphs()
	cue := ""
	if end < total {
		if s.Theme.ASCII {
			cue = fmt.Sprintf(" v %d more ", total-end)
		} else {
			cue = fmt.Sprintf(" ↓ %d more ", total-end)
		}
	} else if start > 0 {
		if s.Theme.ASCII {
			cue = fmt.Sprintf(" ^ %d more ", start)
		} else {
			cue = fmt.Sprintf(" ↑ %d more ", start)
		}
	}
	if cue != "" {
		cueWidth := ansi.StringWidth(cue)
		if railWidth >= cueWidth+2 {
			lead := railWidth - cueWidth - 1
			return s.paintBorderColor(strings.Repeat(h, lead), borderColor) +
				s.paintPanel(cue, s.Theme.Muted, false) +
				s.paintBorderColor(h, borderColor)
		}
	}
	return s.paintBorderColor(strings.Repeat(h, railWidth), borderColor)
}

func (s ServiceScreen) renderTop(innerWidth, railWidth int) string {
	tl, tr, _, _, h, _, _, _ := s.glyphs()
	if s.TopLeft != "" || s.TopRight != "" {
		rightWidth := max(0, innerWidth-railWidth-1)
		leftFocused := s.TopLeftFocused
		leftBorder, leftTitleColor := s.Theme.Border, s.Theme.Muted
		if leftFocused {
			leftBorder, leftTitleColor = s.Theme.Accent, s.Theme.Accent
		}
		rightFocused := s.TopRightFocused
		rightBorder, rightTitleColor := s.Theme.Border, s.Theme.Muted
		if rightFocused {
			rightBorder, rightTitleColor = s.Theme.Accent, s.Theme.Accent
		}
		leftTitle := s.activeTitle(s.TopLeft, leftFocused)
		rightTitle := s.activeTitle(s.TopRight, rightFocused)
		badgeColor := s.BadgeColor
		if badgeColor == "" {
			badgeColor = s.Theme.Text
		}
		if railWidth <= 0 {
			frameColor := s.Theme.Border
			if leftFocused || rightFocused {
				frameColor = s.Theme.Accent
			}
			segment := s.borderHeadingBadge(innerWidth, rightTitle, s.Badge, frameColor, rightTitleColor, badgeColor, rightFocused)
			return s.paintBorderColor(tl, frameColor) + segment + s.paintBorderColor(tr, frameColor)
		}
		left := s.borderHeading(railWidth, leftTitle, leftBorder, leftTitleColor, leftFocused)
		right := s.borderHeadingBadge(rightWidth, rightTitle, s.Badge, rightBorder, rightTitleColor, badgeColor, rightFocused)
		junctionColor := s.Theme.Border
		if leftFocused || rightFocused {
			junctionColor = s.Theme.Accent
		}
		return s.paintBorderColor(tl, leftBorder) + left +
			s.paintBorderColor(s.topJunction(), junctionColor) + right +
			s.paintBorderColor(tr, rightBorder)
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
	frameColor := s.Theme.Border
	if s.TopLeftFocused || s.TopRightFocused {
		frameColor = s.Theme.Accent
	}
	out := s.paintBorderColor(tl, frameColor)
	if title != "" {
		out += s.Theme.Paint(title, titleColor, s.Theme.Panel)
	}
	out += s.paintBorderColor(strings.Repeat(h, fill), frameColor)
	if badge != "" {
		color := s.BadgeColor
		if color == "" {
			color = s.Theme.Text
		}
		out += s.Theme.Paint(badge, color, s.Theme.Panel)
	}
	return out + s.paintBorderColor(tr, frameColor)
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
	start := 0
	if target >= height {
		start = target - height + 1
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
	border := s.Theme.Border
	if spec.Focused {
		border = s.Theme.Accent
	}
	return s.renderSeparatorStyled(width, spec, border, border, border, spec.Focused)
}

func (s ServiceScreen) renderSeparatorStyled(width int, spec ServiceSeparator, ruleColor, leftColor, rightColor lipgloss.Color, focused bool) string {
	_, _, _, _, h, _, _, _ := s.glyphs()
	titleColor := s.Theme.Muted
	if focused {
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
		displayTitle := s.activeTitle(spec.Title, focused)
		if displayTitle != "" && width >= 4 {
			title = ansi.Truncate(displayTitle, width-3, "")
		}
		if title == "" {
			segment = paintRule(strings.Repeat(h, width), ruleColor)
		} else {
			lead := paintRule(h+" ", ruleColor)
			body := paintTitle(title, titleColor, focused)
			trailer := paintRule(" ", ruleColor)
			fill := max(0, width-ansi.StringWidth(h+" "+title+" "))
			segment = lead + body + trailer + paintRule(strings.Repeat(h, fill), ruleColor)
		}
	}
	return paintRule(s.leftTee(), leftColor) + segment + paintRule(s.rightTee(), rightColor)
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
	hasTopPanels := s.TopLeft != "" || s.TopRight != ""
	sepRows := make([]int, 0, len(s.Separators))
	for row := range s.Separators {
		if row >= 0 && row < innerHeight {
			sepRows = append(sepRows, row)
		}
	}
	sort.Ints(sepRows)
	bandFocusedBelow := func(row int) bool {
		focus := s.TopRightFocused
		for _, sepRow := range sepRows {
			if sepRow >= row {
				break
			}
			focus = s.Separators[sepRow].Focused
		}
		return focus
	}
	lastBandFocused := s.TopRightFocused
	if len(sepRows) > 0 {
		lastBandFocused = s.Separators[sepRows[len(sepRows)-1]].Focused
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
				if hasTopPanels {
					ruleAccent := spec.Focused || bandFocusedBelow(row)
					ruleColor := s.Theme.Border
					if ruleAccent {
						ruleColor = s.Theme.Accent
					}
					leftTeeColor := s.Theme.Border
					if s.TopLeftFocused || ruleAccent {
						leftTeeColor = s.Theme.Accent
					}
					rightTeeColor := s.Theme.Border
					if ruleAccent {
						rightTeeColor = s.Theme.Accent
					}
					outerLeftColor := s.Theme.Border
					if s.TopLeftFocused {
						outerLeftColor = s.Theme.Accent
					}
					lines = append(lines, s.paintBorderColor(v, outerLeftColor)+rail+
						s.renderSeparatorStyled(contentWidth, spec, ruleColor, leftTeeColor, rightTeeColor, spec.Focused))
				} else {
					lines = append(lines, s.paintBorder(v)+rail+s.renderSeparator(contentWidth, spec))
				}
			} else {
				if hasTopPanels {
					ruleAccent := spec.Focused || bandFocusedBelow(row)
					ruleColor := s.Theme.Border
					if ruleAccent {
						ruleColor = s.Theme.Accent
					}
					teeColor := s.Theme.Border
					if s.TopLeftFocused || s.TopRightFocused || ruleAccent {
						teeColor = s.Theme.Accent
					}
					lines = append(lines, s.renderSeparatorStyled(innerWidth, spec, ruleColor, teeColor, teeColor, spec.Focused))
				} else {
					lines = append(lines, s.renderSeparator(innerWidth, spec))
				}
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
			if hasTopPanels {
				outerLeftColor := s.Theme.Border
				if s.TopLeftFocused {
					outerLeftColor = s.Theme.Accent
				}
				bandFocused := bandFocusedBelow(row)
				dividerColor := s.Theme.Border
				if s.TopLeftFocused || bandFocused {
					dividerColor = s.Theme.Accent
				}
				outerRightColor := s.Theme.Border
				if bandFocused {
					outerRightColor = s.Theme.Accent
				}
				line = s.paintBorderColor(v, outerLeftColor) + rail +
					s.paintBorderColor(v, dividerColor) + content +
					s.paintBorderColor(v, outerRightColor)
			} else {
				divider := s.paintBorder(v)
				if s.TopLeftFocused {
					divider = s.paintBorderColor(v, s.Theme.Accent)
				}
				line = s.paintBorder(v) + rail + divider + content + s.paintBorder(v)
			}
		} else {
			sideColor := s.Theme.Border
			if s.TopLeftFocused || s.TopRightFocused {
				sideColor = s.Theme.Accent
			}
			line = s.paintBorderColor(v, sideColor) + content + s.paintBorderColor(v, sideColor)
		}
		lines = append(lines, line)
	}
	var bottomLine string
	if railWidth > 0 {
		bottomLeftColor := s.Theme.Border
		if hasTopPanels && s.TopLeftFocused {
			bottomLeftColor = s.Theme.Accent
		}
		junctionColor := s.Theme.Border
		rightColor := s.Theme.Border
		if hasTopPanels {
			if s.TopLeftFocused || lastBandFocused {
				junctionColor = s.Theme.Accent
			}
			if lastBandFocused {
				rightColor = s.Theme.Accent
			}
		}
		bottomLine = s.paintBorderColor(bl, bottomLeftColor) +
			s.bottomRailSegment(railWidth, start, end, len(s.Rail), bottomLeftColor) +
			s.paintBorderColor(junction, junctionColor) +
			s.paintBorderColor(strings.Repeat(h, contentWidth), rightColor) +
			s.paintBorderColor(br, rightColor)
	} else {
		frameColor := s.Theme.Border
		if s.TopLeftFocused || s.TopRightFocused {
			frameColor = s.Theme.Accent
		}
		bottomLine = s.paintBorderColor(bl, frameColor) +
			s.paintBorderColor(strings.Repeat(h, innerWidth), frameColor) +
			s.paintBorderColor(br, frameColor)
	}
	lines = append(lines, bottomLine)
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
