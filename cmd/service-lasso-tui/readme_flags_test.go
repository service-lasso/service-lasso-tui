package main

import (
	"io"
	"os"
	"regexp"
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

// Issue #161: README must document only flags the command actually defines.
func definedStartupFlags(t *testing.T) *startupOccurrence {
	t.Helper()
	startup := &startupOccurrence{}
	startup.ParserDiagnostic.Writer = io.Discard
	if status := runPublicCommand(startup, lifetime.NewReceiver(), "service-lasso-tui", []string{"-h"}, nil); status != 2 || startup.Flags == nil {
		t.Fatalf("help parse status=%d flags=%v", status, startup.Flags != nil)
	}
	return startup
}

func TestReadmeDocumentsOnlyDefinedFlags(t *testing.T) {
	readme, err := os.ReadFile("../../README.md")
	if err != nil {
		t.Fatal(err)
	}
	text := string(readme)
	if strings.Contains(text, "service-lasso-tui --compat-v1") || strings.Contains(text, "./cmd/service-lasso-tui --compat-v1") {
		t.Fatal("README still shows a --compat-v1 invocation")
	}
	startup := definedStartupFlags(t)
	flagPattern := regexp.MustCompile(`--([a-z][a-z0-9-]*)`)
	checked := 0
	for _, line := range strings.Split(text, "\n") {
		if !strings.Contains(line, "service-lasso-tui ") && !strings.HasPrefix(strings.TrimSpace(line), "| `--") {
			continue
		}
		for _, match := range flagPattern.FindAllStringSubmatch(line, -1) {
			if match[1] == "compat-v1" && !strings.Contains(line, "service-lasso-tui ") {
				continue // the README explicitly says this flag does not exist
			}
			rust, tail := selectRust([]string{match[0]}, "", "", "")
			if len(tail) == 0 && (rust || match[0] == "--go") {
				checked++
				continue
			}
			if startup.Flags.Lookup(match[1]) == nil {
				t.Errorf("README documents --%s, which service-lasso-tui does not define: %q", match[1], strings.TrimSpace(line))
			}
			checked++
		}
	}
	for _, name := range []string{"api", "connect", "connections", "profile", "theme", "token-env", "version"} {
		if !strings.Contains(text, "`--"+name) {
			t.Errorf("README does not document defined flag --%s", name)
		}
	}
	if checked < 5 {
		t.Fatalf("expected README flag references to be checked, saw %d", checked)
	}
}

func TestCompatV1IsNotADefinedFlag(t *testing.T) {
	startup := &startupOccurrence{}
	var diagnostic strings.Builder
	startup.ParserDiagnostic.Writer = &diagnostic
	status := runPublicCommand(startup, lifetime.NewReceiver(), "service-lasso-tui", []string{"--compat-v1", "--api", "http://127.0.0.1:17883"}, nil)
	if status != 2 || startup.ParseFailure == nil {
		t.Fatalf("status=%d parse=%v", status, startup.ParseFailure)
	}
	if !strings.Contains(diagnostic.String(), "flag provided but not defined: -compat-v1") {
		t.Fatalf("diagnostic=%q", diagnostic.String())
	}
}
