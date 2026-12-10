package main

import (
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

// Issue #188: an unsupported --theme fails before any runtime resolution with
// an actionable error instead of silently falling back to another palette.
func TestInvalidThemeIsRejectedBeforeRuntimeResolution(t *testing.T) {
	startup := &startupOccurrence{}
	status := runPublicCommand(startup, lifetime.NewReceiver(), "service-lasso-tui", []string{"--theme", "purple"}, nil)
	if status != 2 || startup.Failure == nil || startup.ResolveFailure != nil {
		t.Fatalf("status=%d failure=%v resolve=%v", status, startup.Failure, startup.ResolveFailure)
	}
	if !strings.Contains(startup.Failure.Error(), "default, light or high-contrast") {
		t.Fatalf("unclear theme error: %v", startup.Failure)
	}
}
