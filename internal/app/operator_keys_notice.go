package app

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"sync"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

const operatorKeysRevision = 2
const operatorKeysChanged = "Keys changed · r refresh → F5/Ctrl+R · B dependencies → d · d remove → D · R recovery → r · h backups → b · uppercase S/X/R/L/D actions"

// configureKeysNotice records presentation metadata in the user's config area.
// Runtime credentials and operation records have their own existing owners.
func configureKeysNotice(model tea.Model) tea.Model {
	m, ok := model.(operatorModel)
	if !ok {
		return model
	}
	directory, err := os.UserConfigDir()
	if err != nil {
		return model
	}
	m.keysNoticePath = filepath.Join(directory, "service-lasso", "tui-preferences.json")
	raw, err := os.ReadFile(m.keysNoticePath)
	var settings struct {
		KeysRevision int `json:"keysRevision"`
	}
	if err == nil {
		_ = json.Unmarshal(raw, &settings)
	}
	m.keysNotice = settings.KeysRevision < operatorKeysRevision
	m.preferences = readOperatorPreferences()
	m.preferences.Theme = operatorPresentationThemeChoice
	m.preferences.ASCII = operatorASCII
	return m
}
func (m *operatorModel) acknowledgeKeysNotice() {
	if !m.keysNotice {
		return
	}
	m.keysNotice = false
	if m.keysNoticePath == "" {
		return
	}
	if err := persistKeysRevision(m.keysNoticePath); err != nil {
		m.warning = "Keys notice acknowledged for this session; presentation preferences could not be saved."
	}
}
func persistKeysRevision(path string) error {
	revision, _ := json.Marshal(operatorKeysRevision)
	return persistPresentationMetadata(path, map[string]json.RawMessage{"keysRevision": revision})
}

var presentationMetadataMutex sync.Mutex

func persistPresentationMetadata(path string, updates map[string]json.RawMessage) error {
	presentationMetadataMutex.Lock()
	defer presentationMetadataMutex.Unlock()
	settings := map[string]json.RawMessage{}
	if raw, err := os.ReadFile(path); err == nil {
		if err = json.Unmarshal(raw, &settings); err != nil {
			return err
		}
	} else if !os.IsNotExist(err) {
		return err
	}
	if settings == nil {
		settings = map[string]json.RawMessage{}
	}
	for key, value := range updates {
		settings[key] = value
	}
	raw, err := json.MarshalIndent(settings, "", "  ")
	if err != nil {
		return err
	}
	if err = os.MkdirAll(filepath.Dir(path), 0700); err != nil {
		return err
	}
	file, err := os.CreateTemp(filepath.Dir(path), ".tui-preferences-*")
	if err != nil {
		return err
	}
	defer os.Remove(file.Name())
	if _, err = file.Write(append(raw, '\n')); err != nil {
		file.Close()
		return err
	}
	if err = file.Close(); err != nil {
		return err
	}
	return os.Rename(file.Name(), path)
}
func (m operatorModel) keysNoticeRows(width int) []string {
	return operatorReviewWrap(operatorKeysChanged+" · Continue with any navigation key.", max(1, width))
}
func (m operatorModel) insertKeysNotice(body []string) []string {
	if !m.keysNotice || m.navigationLevel() != 1 || m.helpOpen || m.palette != nil {
		return body
	}
	notice := m.keysNoticeRows(max(1, m.width-4))
	for i := len(body) - len(notice); i >= 0; i-- {
		empty := true
		for j := range notice {
			empty = empty && strings.TrimSpace(ansi.Strip(body[i+j])) == ""
		}
		if empty {
			result := append([]string(nil), body...)
			copy(result[i:], notice)
			return result
		}
	}
	return append(notice, body...)
}
