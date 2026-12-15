package ui

func Modal(title string, body []string, width, height int, t Theme) []string {
	return (Panel{Title: title, Lines: body, Width: width, Height: height, Theme: t}).Render()
}
