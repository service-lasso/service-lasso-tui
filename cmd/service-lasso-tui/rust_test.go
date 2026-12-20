package main

import (
	"crypto/sha256"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"testing"
)

func TestRustSelection(t *testing.T) {
	for _, tc := range []struct {
		args                       []string
		pref, profile, connections string
		rust                       bool
		want                       []string
	}{
		{nil, "rust", "", "", true, nil}, {nil, "rust", "remote", "", false, nil}, {nil, "rust", "", "saved", false, nil},
		{[]string{"--go", "--version"}, "rust", "", "", false, []string{"--version"}},
		{[]string{"--profile", "remote"}, "rust", "", "", false, []string{"--profile", "remote"}},
		{[]string{"--rust", "--demo"}, "", "", "", true, []string{"--demo"}},
		{nil, "", "", "", false, nil},
	} {
		got, args := selectRust(tc.args, tc.pref, tc.profile, tc.connections)
		if got != tc.rust || !slices.Equal(args, tc.want) {
			t.Fatalf("selection %v", tc)
		}
	}
}
func TestRustIntegrity(t *testing.T) {
	file := filepath.Join(t.TempDir(), "rust")
	data := []byte("matched")
	digest := fmt.Sprintf("%x", sha256.Sum256(data))
	if verifyRust(file, digest) == nil {
		t.Fatal("missing file accepted")
	}
	if err := os.WriteFile(file, data, 0700); err != nil {
		t.Fatal(err)
	}
	if err := verifyRust(file, digest); err != nil {
		t.Fatal(err)
	}
	if verifyRust(file, "") == nil {
		t.Fatal("unbound file accepted")
	}
	if err := os.WriteFile(file, []byte("changed"), 0700); err != nil {
		t.Fatal(err)
	}
	if verifyRust(file, digest) == nil {
		t.Fatal("changed file accepted")
	}
}
