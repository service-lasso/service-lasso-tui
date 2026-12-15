package ui

// Toast presents an already-owned status message. Notification delivery,
// lifetime and inbox mutation remain outside this presentation primitive.
func Toast(message string, width int, t Theme) string {
	return t.Paint(Fit(message, width), t.Info, t.Panel)
}
