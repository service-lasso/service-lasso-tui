package main

import (
	"bytes"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

func TestVersionWithoutConnectionOrTerminal(t *testing.T) {
	for _, test := range []struct{ version, commit, want string }{
		{"dev", "", "dev\n"},
		{"2026.12.6-1234567", "1234567890123456789012345678901234567890", "2026.12.6-1234567 1234567890123456789012345678901234567890\n"},
	} {
		t.Run(test.version, func(t *testing.T) {
			oldVersion, oldCommit := releaseVersion, releaseCommit
			defer func() { releaseVersion, releaseCommit = oldVersion, oldCommit }()
			releaseVersion, releaseCommit = test.version, test.commit
			t.Setenv("SERVICE_LASSO_API_URL", "invalid://must-not-resolve")
			var output bytes.Buffer
			startup := &startupOccurrence{Output: &output}
			status := runPublicCommand(startup, lifetime.NewReceiver(), "service-lasso-tui", []string{"--version", "--connections", "missing-profiles.json", "--connect"}, nil)
			if status != 0 || !startup.Returned || startup.Failure != nil {
				t.Fatalf("status=%d failure=%v returned=%v", status, startup.Failure, startup.Returned)
			}
			if output.String() != test.want {
				t.Fatalf("output=%q want=%q", output.String(), test.want)
			}
			if startup.Manager != nil || startup.Client != nil || startup.Initial != nil || startup.Final != nil {
				t.Fatal("version initialized runtime or terminal")
			}
		})
	}
}
