package api

import (
	"encoding/json"
	"os"
	"strings"
)

// PersistConnectionTheme stores only a presentation theme key in the existing
// metadata-only connection file. It preserves every other key, including the
// credential environment names, and never reads, writes or invents a token.
// Existing file permissions are retained; a new file is created 0600.
func PersistConnectionTheme(path, profile, theme string) error {
	path = strings.TrimSpace(path)
	if path == "" {
		return &OperatorError{Stage: "configuration"}
	}
	theme = strings.TrimSpace(theme)
	raw, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	var document map[string]json.RawMessage
	if err := json.Unmarshal(raw, &document); err != nil {
		return err
	}
	if document == nil {
		document = map[string]json.RawMessage{}
	}
	encodedTheme, err := json.Marshal(theme)
	if err != nil {
		return err
	}
	stored := false
	if profile != "" {
		var profiles map[string]json.RawMessage
		if existing, ok := document["profiles"]; ok {
			if err := json.Unmarshal(existing, &profiles); err != nil {
				return err
			}
		}
		if entryRaw, ok := profiles[profile]; ok {
			var entry map[string]json.RawMessage
			if err := json.Unmarshal(entryRaw, &entry); err != nil {
				return err
			}
			if entry == nil {
				entry = map[string]json.RawMessage{}
			}
			if theme == "" {
				delete(entry, "theme")
			} else {
				entry["theme"] = encodedTheme
			}
			encodedEntry, err := json.Marshal(entry)
			if err != nil {
				return err
			}
			profiles[profile] = encodedEntry
			encodedProfiles, err := json.Marshal(profiles)
			if err != nil {
				return err
			}
			document["profiles"] = encodedProfiles
			stored = true
		}
	}
	if !stored {
		if theme == "" {
			delete(document, "theme")
		} else {
			document["theme"] = encodedTheme
		}
	}
	output, err := json.MarshalIndent(document, "", "  ")
	if err != nil {
		return err
	}
	output = append(output, '\n')
	return os.WriteFile(path, output, 0600)
}
