// Test-only overlay. It compiles the unchanged package's actual storage owner.
package app

import (
	"bufio"
	"bytes"
	"fmt"
	"os"
	"path/filepath"
	"testing"
)

func TestRustCustodyInterop(t *testing.T) {
	root := os.Getenv("TUI374_INTEROP_ROOT")
	if root == "" {
		t.Skip("owned interoperability fixture only")
	}
	marker, err := os.ReadFile(filepath.Join(root, ".owned-custody-fixture"))
	if err != nil || string(marker) != "generated-tui374-native-owner-v1" {
		t.Fatal("owned fixture required")
	}
	mode := os.Getenv("TUI374_INTEROP_MODE")
	store, err := acquireOperationStore(filepath.Join(root, "operation-reconciliation.json"))
	if mode == "busy" {
		if err == nil {
			_ = store.close()
			t.Fatal("foreign original exclusion was bypassed")
		}
		fmt.Println("CUSTODY-BUSY")
		return
	}
	if err != nil {
		t.Fatal(err)
	}
	closed := false
	defer func() {
		if !closed {
			if err := store.close(); err != nil {
				t.Error(err)
			}
		}
	}()
	raw, err := store.read()
	if err != nil {
		t.Fatal(err)
	}
	var expected []byte
	if os.Getenv("TUI374_INTEROP_ABSENT") != "1" {
		expected, err = os.ReadFile(filepath.Join(root, "expected-record"))
		if err != nil {
			t.Fatal(err)
		}
	}
	if !bytes.Equal(raw, expected) {
		t.Fatal("exact reference read mismatch")
	}
	switch mode {
	case "read":
	case "hold":
		fmt.Println("CUSTODY-HELD")
		input, err := bufio.NewReader(os.Stdin).ReadByte()
		if err != nil || input != 'x' {
			t.Fatal("explicit release required")
		}
	case "publish":
		replacement, err := os.ReadFile(filepath.Join(root, "replacement-record"))
		if err != nil {
			t.Fatal(err)
		}
		if err := store.publish(replacement); err != nil {
			t.Fatal(err)
		}
	default:
		t.Fatal("unsupported owned mode")
	}
	if err := store.close(); err != nil {
		t.Fatal(err)
	}
	closed = true
	if err := store.close(); err != nil {
		t.Fatal(err)
	}
	fmt.Println("CUSTODY-RELEASED")
}
