package app

import (
	"unicode"
	"unicode/utf8"

	tea "github.com/charmbracelet/bubbletea"
)

const (
	terminalPasteBytes = 2048
	terminalQueueBytes = 4096
)

// The host owns shortcuts and all input decoding. Only supported keys become
// PTY bytes; a pasted control string cannot turn into terminal keystrokes.
func operatorTerminalKeyBytes(key tea.KeyMsg) []byte {
	if key.Alt {
		return nil
	}
	if key.Type == tea.KeyRunes {
		if len(key.Runes) > terminalPasteBytes {
			return nil
		}
		var data []byte
		for index, r := range key.Runes {
			switch {
			case key.Paste && r == '\n':
				data = append(data, '\r')
			case key.Paste && (r == '\r' || r == '\t'):
				// Normalize conventional CRLF to one PTY Enter. An isolated CR
				// is admitted as an Enter as well.
				if r != '\r' || index+1 == len(key.Runes) || key.Runes[index+1] != '\n' {
					data = append(data, byte(r))
				}
			case unicode.IsPrint(r) || r == '\u200d':
				data = utf8.AppendRune(data, r)
			default:
				clear(data)
				return nil
			}
			if len(data) > terminalPasteBytes {
				clear(data)
				return nil
			}
		}
		return data
	}
	if key.Paste {
		return nil
	}
	var encoded string
	switch key.Type {
	case tea.KeyEnter:
		encoded = "\r"
	case tea.KeyBackspace:
		encoded = "\x7f"
	case tea.KeyTab:
		encoded = "\t"
	case tea.KeyEscape:
		encoded = "\x1b"
	case tea.KeyUp:
		encoded = "\x1b[A"
	case tea.KeyDown:
		encoded = "\x1b[B"
	case tea.KeyRight:
		encoded = "\x1b[C"
	case tea.KeyLeft:
		encoded = "\x1b[D"
	case tea.KeyHome:
		encoded = "\x1b[H"
	case tea.KeyEnd:
		encoded = "\x1b[F"
	case tea.KeyDelete:
		encoded = "\x1b[3~"
	case tea.KeySpace:
		encoded = " "
	}
	return []byte(encoded)
}
