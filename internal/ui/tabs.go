package ui

import (
	"github.com/charmbracelet/x/ansi"
	"strings"
)

// Tabs wraps complete labels. No key hint is ellipsized or silently discarded.
func Tabs(labels []string, selected, width int) []string {
	out := []string{}
	line := ""
	for i, label := range labels {
		if i == selected {
			label = "[" + label + "]"
		}
		if line != "" && ansi.StringWidth(line+"  "+label) > width {
			out = append(out, line)
			line = ""
		}
		if line != "" {
			line += "  "
		}
		if ansi.StringWidth(label) > width {
			for _, part := range strings.Split(ansi.Hardwrap(label, max(1, width), false), "\n") {
				if line != "" {
					out = append(out, line)
				}
				line = part
			}
			continue
		}
		line += label
	}
	if line != "" {
		out = append(out, line)
	}
	return out
}
