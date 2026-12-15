package ui

func StateGlyph(state string, ascii bool) string {
	glyph := "○"
	switch state {
	case "running":
		glyph = "●"
	case "degraded":
		glyph = "▲"
	case "stopped":
		glyph = "■"
	case "failed":
		glyph = "✕"
	}
	if ascii {
		switch state {
		case "running":
			return "+"
		case "degraded":
			return "!"
		case "stopped":
			return "-"
		case "failed":
			return "x"
		}
		return "o"
	}
	return glyph
}
func Badge(state string, t Theme) string {
	color := t.Muted
	switch state {
	case "running":
		color = t.OK
	case "degraded":
		color = t.Warn
	case "failed":
		color = t.Danger
	}
	return t.Paint(StateGlyph(state, t.ASCII)+" "+state, color, t.Panel)
}
