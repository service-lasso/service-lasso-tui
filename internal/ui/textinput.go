package ui

import "github.com/charmbracelet/bubbles/textinput"

// TextInput is a presentation adapter. The operator's existing literal-input
// reducer remains the authority for editing, previews and confirmation.
func TextInput(label, value string, width int, secret bool) string {
	input := textinput.New()
	input.Prompt = label + ": "
	input.SetValue(value)
	input.Width = max(1, width-len(input.Prompt))
	input.Blur()
	if secret {
		input.EchoMode = textinput.EchoPassword
		input.EchoCharacter = '*'
	}
	return Fit(input.View(), width)
}
