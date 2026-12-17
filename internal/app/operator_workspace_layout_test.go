package app

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestWorkspaceLayouts(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			withForcedColor(t, true)
			t.Setenv("NO_COLOR", "")
			if err := SetOperatorTheme("dark"); err != nil {
				t.Fatal(err)
			}
			now := time.Date(2026, 12, 15, 0, 0, 0, 0, time.UTC)
			stack := stackFixture()
			stack.width, stack.height = size[0], size[1]
			stack.observationClock = func() time.Time { return now }
			stack.acceptPageSelection(stack.ticket())
			beforeRow := stack.row
			stack.cycleStackPane(1)
			if stack.row != beforeRow || stack.stackPane != 1 || stack.stackLogsDock {
				t.Fatal("inspector cycle changed service or opened dock")
			}
			stack.cycleStackPane(1)
			if stack.row != beforeRow || stack.stackPane != 2 || !stack.stackLogsDock {
				t.Fatal("Logs pane not adjacent")
			}
			stack.workspace = operatorWorkspace{Ticket: stack.ticket(), Service: stack.workspaceService(), Receipt: now, Logs: []api.OperatorLogRow{{Time: "00:00:00", Stream: "stdout", Text: "Service ready"}, {Time: "00:00:01", Stream: "stderr", Text: "WARN retry completed"}}}
			summary := stack.workspaceSummary()
			stack.workspace.Definition, stack.workspace.Generation, stack.workspace.ModelEpoch = summary.DefinitionRevision, summary.Generation, summary.ModelEpoch
			dock := ansi.Strip(stack.View())
			if !strings.Contains(dock, "Logs · demo-api") || !strings.Contains(dock, "WARN retry completed") {
				t.Fatalf("dock did not render selected service logs\n%s", dock)
			}
			stack.zoomStackPane()
			zoom := stack.View()
			stack.width, stack.height = 140, 40
			_ = stack.View()
			if stack.row != beforeRow || stack.navigationLevel() != 1 || stack.stackPane != 2 || !stack.stackZoom {
				t.Fatal("resize lost pane or reached another level")
			}
			overview := serviceDetailsModel(size[0], size[1])
			overview.observationClock = func() time.Time { return now }
			overview.workspace = operatorWorkspace{Ticket: overview.ticket(), Service: overview.service, Receipt: now, Logs: stack.workspace.Logs}
			overview.actionAvailability = &operatorActionAvailability{Ticket: overview.ticket(), Service: overview.service, Generation: overview.detail.Summary.Generation, At: now, Lifecycle: api.OperatorLifecycleAvailability{Availability: api.OperatorAvailability{Supported: true, Available: true}, Capabilities: []api.OperatorCapability{{ID: "service_start", Availability: api.OperatorAvailability{Supported: true, Available: true}}}}}

			initial := overview.View()
			overview.row = 12
			scrolled := overview.View()
			for _, frame := range []string{dock, zoom, initial, scrolled} {
				lines := strings.Split(ansi.Strip(frame), "\n")
				if len(lines) != size[1] {
					t.Fatal("workspace height overflow")
				}
				for _, line := range lines {
					if ansi.StringWidth(line) != size[0] {
						t.Fatal("workspace width overflow")
					}
				}
			}
			teatest.RequireEqualOutput(shellGoldenTB{t}, []byte("=== Stack Logs dock ===\n"+dock+"\n=== Logs zoom ===\n"+zoom+"\n=== Overview ===\n"+initial+"\n=== Overview scrolled ===\n"+scrolled+"\n"))
		})
	}
}
