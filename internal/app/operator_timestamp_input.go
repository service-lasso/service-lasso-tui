package app

import tea "github.com/charmbracelet/bubbletea"

// ConPTY can expose a synthetic zero UnicodeChar around Ctrl+V. A typed
// RFC3339 timestamp cannot contain NUL. Drop it before consuming the quote
// arm; leave paste and every other editor's deliberate C0 data untouched.
func (m operatorModel) timestampKey(key tea.KeyMsg) (tea.KeyMsg, bool) {
	if m.helpOpen || m.palette != nil || m.terminal != nil || m.logSearchDraft != nil || key.Paste ||
		m.draft.Action != "queue_defer" || !m.draft.Dirty || m.draft.Sent || m.draft.Retired {
		return key, false
	}
	if key.Type == tea.KeyNull {
		return key, true
	}
	if key.Type != tea.KeyRunes {
		return key, false
	}
	nul := false
	for _, r := range key.Runes {
		if r == 0 {
			nul = true
			break
		}
	}
	if !nul {
		return key, false
	}
	clean := make([]rune, 0, len(key.Runes))
	for _, r := range key.Runes {
		if r != 0 {
			clean = append(clean, r)
		}
	}
	if len(clean) == 0 {
		return key, true
	}
	key.Runes = clean
	return key, false
}
