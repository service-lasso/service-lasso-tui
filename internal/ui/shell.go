package ui

import (
	"github.com/charmbracelet/x/ansi"
	"strings"
)

// Screen is a view's presentation contract. Footer strings remain owned by the
// binding registry; components never synthesize shortcuts.
type ObservationState uint8

const (
	ObservationUnknown ObservationState = iota
	ObservationCurrent
	ObservationRetained
)

type Screen struct {
	LiteralBody                 bool
	BodyState                   ObservationState
	Header, Breadcrumb          string
	Tabs, SubTabs               []string
	Body                        []string
	ContextFooter, GlobalFooter []string
	Service                     *ServiceScreen
}
type Shell struct {
	Width, Height int
	Theme         Theme
}

func Fit(s string, width int) string {
	if width <= 0 {
		return ""
	}
	s = ansi.Truncate(s, width, "")
	return s + strings.Repeat(" ", max(0, width-ansi.StringWidth(s)))
}
func (s Shell) Render(screen Screen) string {
	if s.Width <= 0 || s.Height <= 0 {
		return ""
	}
	lines := []string{}
	if screen.Header != "" {
		lines = append(lines, s.Theme.Paint(Fit(screen.Header, s.Width), s.Theme.Text, s.Theme.Panel))
	}
	if screen.Breadcrumb != "" {
		lines = append(lines, s.Theme.Paint(Fit(screen.Breadcrumb, s.Width), s.Theme.Accent, s.Theme.Bg))
	}
	for _, row := range append(append([]string{}, screen.Tabs...), screen.SubTabs...) {
		if s.Height < 4 {
			lines = append(lines, ansi.Truncate(row, s.Width, ""))
		} else {
			lines = append(lines, Fit(row, s.Width))
		}
	}
	footer := append(append([]string{}, screen.ContextFooter...), screen.GlobalFooter...)
	budget := max(0, s.Height-len(lines)-len(footer))
	for i := 0; i < budget; i++ {
		row := ""
		if i < len(screen.Body) {
			row = screen.Body[i]
		}
		if screen.BodyState == ObservationRetained {
			row = s.Theme.Paint(ansi.Strip(row), s.Theme.Muted, s.Theme.Bg)
		}
		if s.Height < 4 {
			lines = append(lines, ansi.Truncate(row, s.Width, ""))
		} else {
			lines = append(lines, Fit(row, s.Width))
		}
	}
	lines = append(lines, footer...)
	if len(lines) > s.Height {
		lines = lines[:s.Height]
	}
	for i := range lines {
		if s.Theme.Mono {
			lines[i] = ansi.Strip(lines[i])
		}
		if s.Height < 4 {
			lines[i] = ansi.Truncate(lines[i], s.Width, "")
		} else {
			lines[i] = s.Theme.Paint(Fit(lines[i], s.Width), s.Theme.Text, s.Theme.Bg)
		}
	}
	return strings.Join(lines, "\n")
}
