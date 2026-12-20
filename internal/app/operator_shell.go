package app

import (
	"sort"
	"strings"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type operatorShellLine struct {
	text        string
	footer      bool
	chrome      string
	sourceIndex int
}

// Run the established viewport algorithm on stable line identities so literal
// inspection text can never impersonate an application-owned footer.
func operatorShellViewport(lines []string, height, focus int, pinned []int, footerStart, tabLine int, serviceChromeEnd ...int) []operatorShellLine {
	tagged := make([]operatorShellLine, len(lines))
	for i, line := range lines {
		tagged[i] = operatorShellLine{text: line, footer: i >= footerStart, sourceIndex: i}
		switch i {
		case 0:
			tagged[i].chrome = "header"
		case 1:
			tagged[i].chrome = "breadcrumb"
		case 2:
			tagged[i].chrome = "title"
		}
		if len(serviceChromeEnd) > 0 && serviceChromeEnd[0] > 0 && i > 0 && i < serviceChromeEnd[0] {
			tagged[i].chrome = "service-header"
			if i == 1 {
				tagged[i].chrome = "service-breadcrumb"
			}
			if i > 1 && i < serviceChromeEnd[0]-4 {
				tagged[i].chrome = "service-tabs"
			}
		}
		if i == tabLine || len(serviceChromeEnd) > 1 && tabLine >= 0 && i >= tabLine && i < serviceChromeEnd[1] {
			tagged[i].chrome = "tabs"
		}
	}
	// Preserve the complete application-owned footer block when space permits.
	for i := footerStart; i < len(lines); i++ {
		pinned = append(pinned, i)
	}
	if height >= 24 {
		height -= 2
	}
	return operatorViewport(tagged, height, focus, pinned)
}

// operatorShell composes application-owned chrome after safety selection. It
// never borrows rows from warnings, drafts or focus. Dedicated dashboards and
// managed terminal output retain their own renderers.
func (m operatorModel) operatorShell(lines []operatorShellLine) string {
	width := m.width
	if width <= 0 || m.height <= 0 {
		return ""
	}
	margin := 0
	if width >= 80 {
		margin = 2
	}
	inner := width - 2*margin
	body := make([]operatorShellLine, 0, len(lines))
	footers := make([]operatorShellLine, 0, 2)
	for _, line := range lines {
		if line.footer {
			footers = append(footers, line)
		} else {
			body = append(body, line)
		}
	}
	// Selection priority must not reorder context rows below global recovery.
	sort.SliceStable(footers, func(i, j int) bool { return footers[i].sourceIndex < footers[j].sourceIndex })
	// Fill the canvas even for a single-row read. Footer movement is presentation
	// only; omitted recovery lines in tiny safety-priority viewports stay omitted.
	target := m.height
	if m.height >= 24 {
		target -= 2
	}
	for len(body)+len(footers) < target {
		body = append(body, operatorShellLine{})
	}
	body = append(body, footers...)
	rendered := make([]string, len(body))
	for i, item := range body {
		line := item.text
		style := operatorBaseStyle
		text := ansi.Truncate(operatorText(line), inner, "")
		switch {
		case item.chrome == "header":
			header := m
			if m.navigationLevel() == 3 {
				header.errorText = ""
			}
			text = header.operatorConnectionHeader(inner)
		case item.chrome == "tabs":
			text = ansi.Truncate(operatorText(line), inner, "")
			style = operatorBandStyle
		case item.footer:
			style = operatorBandStyle
		case item.chrome == "service-header":
			style = operatorBaseStyle
		case item.chrome == "service-breadcrumb" || item.chrome == "breadcrumb":
			style = operatorBandStyle.Bold(true).Foreground(operatorTeal)
		case item.chrome == "service-tabs":
			style = operatorBandStyle
		case item.chrome == "title":
			style = operatorBandStyle.Bold(true).Foreground(operatorTeal)
		case strings.HasPrefix(line, "> "):
			style = operatorFocusStyle
		case strings.HasPrefix(line, "Error:"):
			style = tuiErrorStyle
		case strings.HasPrefix(line, "Retained warning:"), strings.HasPrefix(line, "Notice:"), strings.HasPrefix(line, "Storage custody:"), strings.HasPrefix(line, "Original service refresh failed:"):
			style = tuiWarningStyle
		case strings.HasPrefix(line, "L1 "), strings.HasPrefix(line, "L2 "), strings.HasPrefix(line, "L3 "):
			style = tuiMetaStyle
		}
		content := text
		if tuiColorEnabled() || margin > 0 || m.height >= 4 {
			content = padLine(text, inner)
		}
		content = operatorRender(style, content)
		gutter := strings.Repeat(" ", margin)
		rendered[i] = operatorRender(operatorCanvasStyle, gutter+content+gutter)
	}
	screen := ui.Screen{}
	for i, item := range body {
		switch {
		case item.footer:
			screen.ContextFooter = append(screen.ContextFooter, rendered[i])
		case item.chrome == "header":
			screen.Header = rendered[i]
		case item.chrome == "breadcrumb" || item.chrome == "service-breadcrumb":
			screen.Breadcrumb = rendered[i]
		case item.chrome == "tabs" || item.chrome == "service-tabs":
			screen.Tabs = append(screen.Tabs, rendered[i])
		default:
			screen.Body = append(screen.Body, rendered[i])
		}
	}
	if len(screen.ContextFooter) > 0 {
		last := len(screen.ContextFooter) - 1
		screen.GlobalFooter = screen.ContextFooter[last:]
		screen.ContextFooter = screen.ContextFooter[:last]
	}
	if m.height >= 24 {
		height := m.height - len(screen.Tabs) - len(screen.ContextFooter) - len(screen.GlobalFooter)
		if screen.Header != "" {
			height--
		}
		if screen.Breadcrumb != "" {
			height--
		}
		// Body lines were already safety-selected with two frame rows reserved.
		screen.Body = (ui.Panel{Title: m.operatorShellTitle(), Lines: screen.Body, Width: width, Height: height, Theme: operatorUITheme()}).Render()
	}

	return m.renderScreen(screen)
}

func (m operatorModel) operatorShellTitle() string {
	if m.journey == "" {
		return "Operator"
	}
	return operatorViewLabel(m.journey)
}
