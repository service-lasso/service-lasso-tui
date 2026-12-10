package api

import (
	"encoding/json"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

func writeThemeConfig(t *testing.T, document map[string]any) string {
	t.Helper()
	raw, err := json.Marshal(document)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "connections.json")
	if err = os.WriteFile(path, raw, 0600); err != nil {
		t.Fatal(err)
	}
	return path
}

func themeEnv(name string) string {
	if name == "THEME_TOKEN" {
		return "themed-token-value"
	}
	return ""
}

// Issue #188: flag > selected profile key > file key > caller default.
func TestConnectionThemePrecedence(t *testing.T) {
	path := writeThemeConfig(t, map[string]any{
		"defaultProfile": "reader",
		"theme":          "high-contrast",
		"profiles": map[string]any{
			"reader": map[string]any{"url": "http://127.0.0.1:17883", "tokenEnv": "THEME_TOKEN", "theme": "light"},
			"plain":  map[string]any{"url": "http://127.0.0.1:17883", "tokenEnv": "THEME_TOKEN"},
		},
	})
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{ConfigPath: path, Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "light" {
		t.Fatalf("profile theme lost: %q", manager.Theme())
	}
	manager, _, err = ResolveOperatorConnections(ConnectionOptions{ConfigPath: path, Profile: "plain", Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "high-contrast" {
		t.Fatalf("file theme lost: %q", manager.Theme())
	}
	manager, _, err = ResolveOperatorConnections(ConnectionOptions{ConfigPath: path, Theme: "default", Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "default" {
		t.Fatalf("flag did not win: %q", manager.Theme())
	}
	manager, _, err = ResolveOperatorConnections(ConnectionOptions{TokenEnv: "THEME_TOKEN", Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "" {
		t.Fatalf("unconfigured theme should fall through to caller default: %q", manager.Theme())
	}
}

func TestPersistConnectionThemeRoundTripWithoutCredentials(t *testing.T) {
	path := writeThemeConfig(t, map[string]any{
		"defaultProfile": "reader",
		"note":           "keep-me",
		"profiles": map[string]any{
			"reader": map[string]any{
				"url":      "http://127.0.0.1:17883",
				"tokenEnv": "THEME_TOKEN",
				"authMode": "local-admin",
				"scopes":   []string{"service-lasso:read"},
			},
		},
	})
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	originalMode := info.Mode().Perm()
	if err := PersistConnectionTheme(path, "reader", "high-contrast"); err != nil {
		t.Fatal(err)
	}
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	text := string(raw)
	for _, want := range []string{`"theme": "high-contrast"`, `"tokenEnv": "THEME_TOKEN"`, `"note": "keep-me"`} {
		if !strings.Contains(text, want) {
			t.Fatalf("persisted file lost %q: %s", want, text)
		}
	}
	if strings.Contains(text, "themed-token-value") {
		t.Fatal("persisted file contains a credential value")
	}
	info, err = os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if info.Mode().Perm() != originalMode {
		t.Fatalf("file permissions changed: %o -> %o", originalMode, info.Mode().Perm())
	}
	if runtime.GOOS != "windows" && info.Mode().Perm() != 0600 {
		t.Fatalf("file permissions are not private: %o", info.Mode().Perm())
	}
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{ConfigPath: path, Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "high-contrast" {
		t.Fatalf("round-trip theme lost: %q", manager.Theme())
	}
}

func TestPersistConnectionThemeFallsBackToFileKey(t *testing.T) {
	path := writeThemeConfig(t, map[string]any{
		"defaultProfile": "reader",
		"profiles": map[string]any{
			"reader": map[string]any{"url": "http://127.0.0.1:17883", "tokenEnv": "THEME_TOKEN"},
		},
	})
	if err := PersistConnectionTheme(path, "not-in-file", "light"); err != nil {
		t.Fatal(err)
	}
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{ConfigPath: path, Env: themeEnv})
	if err != nil {
		t.Fatal(err)
	}
	if manager.Theme() != "light" {
		t.Fatalf("file theme round-trip lost: %q", manager.Theme())
	}
}
