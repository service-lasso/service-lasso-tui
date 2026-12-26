//go:build terminal375probe

// Qualification overlay only: unchanged Go API methods, never a product import.
package api

import (
	"bytes"
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestNativeTerminal375(t *testing.T) {
	origin, token, service := os.Getenv("TERMINAL_TEST_ORIGIN"), os.Getenv("TERMINAL_TEST_ADMIN_TOKEN"), os.Getenv("TERMINAL_TEST_SERVICE")
	input := []byte(os.Getenv("TERMINAL_TEST_INPUT"))
	defer clear(input)
	expected := []byte(os.Getenv("TERMINAL_TEST_EXPECT_TEXT"))
	defer clear(expected)
	result := os.Getenv("TERMINAL_TEST_RESULT")
	if origin == "" || token == "" || (service != "demo" && service != "echo-tui") || len(input) == 0 || len(input) > 2048 || len(expected) == 0 || len(expected) > 256 || !filepath.IsAbs(result) || filepath.Clean(result) != result {
		t.Fatal("explicit owned fixture arguments required")
	}
	client, err := NewOperatorClientWithAuth(origin, nil, token, AuthModeLocalAdmin)
	if err != nil {
		t.Fatal("owned terminal client refused")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	metadata, err := client.OperatorTerminalMetadata(ctx, service)
	if err != nil || !metadata.Availability.Available || !metadata.ReadOnly || !metadata.InputAllowed {
		t.Fatal("native terminal metadata refused")
	}
	viewer, size, err := client.OperatorTerminalAttach(ctx, metadata)
	if err != nil || viewer == nil || !size.valid() || viewer.InputEnabled() {
		t.Fatal("read-only attachment refused")
	}
	cleaned, confirmed := false, false
	cleanup := func() bool {
		if cleaned {
			return confirmed
		}
		cleaned = true
		clean, done := context.WithTimeout(context.WithoutCancel(ctx), 2*time.Second)
		defer done()
		disable := viewer.DisableInput(clean)
		detach := viewer.Detach(clean)
		confirmed = disable == nil && detach == nil && !viewer.InputEnabled()
		return confirmed
	}
	defer cleanup()
	if _, err = viewer.PreviewInput(ctx); err != nil || viewer.InputEnabled() {
		t.Fatal("separate input preview refused")
	}
	if viewer.EnableInput(ctx) != nil || !viewer.InputEnabled() {
		t.Fatal("explicit input enable refused")
	}
	if viewer.Resize(ctx, TerminalSize{Rows: 36, Cols: 120}) != nil {
		t.Fatal("native resize refused")
	}
	if viewer.Input(ctx, input) != nil {
		t.Fatal("native input refused; never resend")
	}
	raw := make([]byte, 0, 262144)
	defer func() { clear(raw) }()
	var cursor int64
	frames, gaps := 0, 0
	matched := false
	deadline := time.Now().Add(8 * time.Second)
	for time.Now().Before(deadline) {
		overflow := false
		output, err := viewer.ReadOutput(ctx, cursor, func(gap bool, data []byte) {
			if gap {
				gaps++
				clear(raw)
				raw = raw[:0]
				return
			}
			frames++
			if len(data) > 262144-len(raw) {
				overflow = true
				return
			}
			raw = append(raw, data...)
		})
		if err != nil || overflow {
			t.Fatal("native output refused")
		}
		cursor = output.Sequence
		if bytes.Contains(raw, expected) {
			matched = true
			break
		}
		if output.Closed && output.Sequence == output.LatestSequence {
			break
		}
		time.Sleep(20 * time.Millisecond)
	}
	if !matched {
		t.Fatal("owned native output witness missing")
	}
	if !cleanup() {
		t.Fatal("native terminal cleanup unconfirmed")
	}
	parent, err := os.Lstat(filepath.Dir(result))
	if err != nil || !parent.IsDir() || parent.Mode()&os.ModeSymlink != 0 {
		t.Fatal("owned result directory required")
	}
	body, err := json.Marshal(map[string]any{"qualified": false, "scope": "unchanged-go-terminal-client", "serviceId": service, "readOnlyInitially": true, "previewDoesNotEnable": true, "inputSentOnce": true, "resizeAck": true, "matchedOutput": true, "disabledConfirmed": true, "detachedConfirmed": true, "frameCount": frames, "gaps": gaps, "byteCount": len(raw), "effectsVerified": false, "uiVerified": false})
	if err != nil {
		t.Fatal("private receipt encoding refused")
	}
	file, err := os.OpenFile(result, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		t.Fatal("new owned result path required")
	}
	n, writeErr := file.Write(body)
	syncErr := file.Sync()
	closeErr := file.Close()
	if writeErr != nil || n != len(body) || syncErr != nil || closeErr != nil {
		t.Fatal("owned result write unconfirmed")
	}
}
