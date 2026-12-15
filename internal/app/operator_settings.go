package app

import (
	"encoding/json"
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"os"
	"time"
)

var operatorPresentationThemeChoice = "auto"

type operatorPreferences struct {
	Theme   string `json:"theme"`
	ASCII   bool   `json:"ascii"`
	Cadence string `json:"cadence"`
	Mouse   bool   `json:"mouse"`
}

// ConfigurePresentation applies saved metadata below explicit startup choices.
func ConfigurePresentation(theme string, ascii bool, asciiExplicit bool) error {
	p := readOperatorPreferences()
	if theme == "" {
		theme = p.Theme
	}
	if err := SetOperatorTheme(theme); err != nil {
		return err
	}
	operatorPresentationThemeChoice = theme
	if operatorPresentationThemeChoice == "" || operatorPresentationThemeChoice == "default" {
		operatorPresentationThemeChoice = "dark"
	}
	if !asciiExplicit {
		ascii = p.ASCII
	}
	SetOperatorASCII(ascii)
	return nil
}
func readOperatorPreferences() operatorPreferences {
	p := operatorPreferences{Theme: "auto", Cadence: "normal"}
	dir, err := os.UserConfigDir()
	if err != nil {
		return p
	}
	raw, err := os.ReadFile(dir + "/service-lasso/tui-preferences.json")
	if err != nil {
		return p
	}
	var saved operatorPreferences
	if json.Unmarshal(raw, &saved) != nil {
		return p
	}
	if saved.Theme != "" && ValidateOperatorTheme(saved.Theme) == nil {
		p.Theme = saved.Theme
	}
	p.ASCII, p.Mouse = saved.ASCII, saved.Mouse
	if saved.Cadence == "normal" || saved.Cadence == "slow" || saved.Cadence == "fast" {
		p.Cadence = saved.Cadence
	}
	return p
}
func (m *operatorModel) settingsKey(k string) tea.Cmd {
	switch k {
	case "esc":
		m.settingsOpen = false
	case "up":
		m.settingsRow = (m.settingsRow + 3) % 4
	case "down":
		m.settingsRow = (m.settingsRow + 1) % 4
	case "enter", "right", "left", " ":
		switch m.settingsRow {
		case 0:
			names := []string{"auto", "dark", "light", "high-contrast"}
			i := 0
			for n, v := range names {
				if v == m.preferences.Theme {
					i = n
				}
			}
			step := 1
			if k == "left" {
				step = 3
			}
			m.preferences.Theme = names[(i+step)%4]
			_ = SetOperatorTheme(m.preferences.Theme)
			operatorPresentationThemeChoice = m.preferences.Theme
		case 1:
			m.preferences.ASCII = !operatorASCII
			SetOperatorASCII(m.preferences.ASCII)
		case 2:
			names := []string{"normal", "slow", "fast"}
			i := 0
			for n, v := range names {
				if v == m.preferences.Cadence {
					i = n
				}
			}
			step := 1
			if k == "left" {
				step = 2
			}
			m.preferences.Cadence = names[(i+step)%3]
		case 3:
			m.preferences.Mouse = !m.preferences.Mouse
		}
		key := []string{"theme", "ascii", "cadence", "mouse"}[m.settingsRow]
		value := []any{m.preferences.Theme, m.preferences.ASCII, m.preferences.Cadence, m.preferences.Mouse}[m.settingsRow]
		raw, _ := json.Marshal(value)
		values := map[string]json.RawMessage{key: raw}
		m.settingsError = ""
		if m.keysNoticePath == "" {
			m.settingsError = "Preferences could not be saved; session only."
		} else if err := persistPresentationMetadata(m.keysNoticePath, values); err != nil {
			m.settingsError = "Preferences could not be saved; session only."
		}
	}
	return nil
}
func (m operatorModel) settingsView() string {
	rows := []string{"Presentation preferences (metadata only)", "Use arrows or Enter to change; Esc returns.", ""}
	for i, value := range []string{"Theme: " + m.preferences.Theme, fmt.Sprintf("ASCII borders: %t", operatorASCII), "Live cadence: " + m.preferences.Cadence, fmt.Sprintf("Mouse preference: %t (Phase 4; inactive)", m.preferences.Mouse)} {
		prefix := "  "
		if i == m.settingsRow {
			prefix = "> "
		}
		rows = append(rows, prefix+value)
	}
	if m.settingsError != "" {
		rows = append(rows, "", m.settingsError)
	}
	return m.overlayScreen("Settings", rows)
}
func (m operatorModel) cadenceInterval(base time.Duration) time.Duration {
	switch m.preferences.Cadence {
	case "slow":
		return base * 2
	case "fast":
		return max(time.Second, base/2)
	}
	return base
}

func (m *operatorModel) beginSettings() tea.Cmd {
	m.settingsOpen = true
	m.preferences.Theme = operatorPresentationThemeChoice
	m.preferences.ASCII = operatorASCII
	return nil
}
