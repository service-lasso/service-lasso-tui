// Package ui contains presentation-only terminal components. It never controls
// navigation, runtime reads, authorization or mutation.
package ui

import "github.com/charmbracelet/lipgloss"

type Theme struct {
	Bg, Panel, Border, Text, Muted, Accent, OK, Warn, Danger, Info, Selection lipgloss.Color
	Mono, ASCII                                                               bool
}

func (t Theme) Paint(s string, fg, bg lipgloss.Color) string {
	if t.Mono {
		return s
	}
	return lipgloss.NewStyle().Foreground(fg).Background(bg).Render(s)
}
