package app

import (
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestConfigLongFieldPathStaysOnOneRow(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		model := intervalConfigFixture(t, size[0], size[1])
		visible := ansi.Strip(model.View())
		found := false
		for _, line := range strings.Split(visible, "\n") {
			if strings.Contains(line, "monitoring.intervalSeconds") && !strings.Contains(line, "FIELD CONSTRAINTS") {
				found = true
				if !strings.Contains(line, "30") || !strings.Contains(line, "available") {
					t.Fatalf("field row split or missing cells at %dx%d: %q", size[0], size[1], line)
				}
			}
			if strings.TrimSpace(line) == "intervalSeconds" || strings.Contains(line, "monitoring ▸") {
				t.Fatalf("field path split at %dx%d: %q", size[0], size[1], line)
			}
		}
		if !found {
			t.Fatalf("field path missing at %dx%d", size[0], size[1])
		}
	}
}

func TestLogsEmptyHintMatchesServiceState(t *testing.T) {
	for _, stopped := range []bool{false, true} {
		m := logsViewTestModel()
		running := "yes"
		if stopped {
			running = "no"
		}
		m.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: m.service, DisplayName: "Echo", Running: running}}
		m.pageSelections["detail"] = operatorPageSelection{Epoch: m.epoch, Service: m.service, Binding: m.binding}
		m.logs.Rows = nil
		m.initializeLogFollow()
		view := ansi.Strip(m.View())
		if stopped {
			if !strings.Contains(view, "No logs yet. S opens the Start review.") {
				t.Fatalf("stopped logs lost Start hint:\n%s", view)
			}
		} else if !strings.Contains(view, "No logs yet for this service.") || strings.Contains(view, "S opens the Start review") {
			t.Fatalf("running logs offered S:\n%s", view)
		}
	}
}

func TestOverviewActionsUseCoreAvailability(t *testing.T) {
	now := time.Date(2026, 12, 15, 0, 0, 0, 0, time.UTC)
	m := serviceDetailsModel(80, 24)
	m.observationClock = func() time.Time { return now }
	ready := api.OperatorAvailability{Supported: true, Available: true}
	m.actionAvailability = &operatorActionAvailability{Ticket: m.ticket(), Service: m.service, Generation: m.detail.Summary.Generation, At: now, Lifecycle: api.OperatorLifecycleAvailability{ServiceID: m.service, Availability: ready, Capabilities: []api.OperatorCapability{{ID: "service_start", Availability: ready}, {ID: "service_stop", Availability: ready}, {ID: "service_restart", Availability: ready}}}}
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "Stop") || !strings.Contains(view, "available") {
		t.Fatalf("overview hid available lifecycle actions:\n%s", view)
	}
	if strings.Contains(view, "Start, stop and restart are not supported") || strings.Contains(view, "not supported by this runtime") {
		t.Fatalf("overview contradicted available lifecycle actions:\n%s", view)
	}
}

func TestServiceRefusalIsNormalNotice(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.warning = "Remove service unavailable · protected service"
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "Notice: Remove service unavailable · protected service") {
		t.Fatalf("refusal notice missing:\n%s", view)
	}
	if strings.Contains(view, "Retained warning:") {
		t.Fatalf("refusal used retained warning jargon:\n%s", view)
	}
}

func TestServiceTaskFramesUseSharedChrome(t *testing.T) {
	editor := configWorkspaceFixture(t)
	editor.width, editor.height = 80, 24
	editor.service = "root"
	editor.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: "root", DisplayName: "Root service", Running: "yes", HealthStatus: "healthy"}}
	editor.pageSelections["detail"] = operatorPageSelection{Epoch: editor.epoch, Service: editor.service, Binding: editor.binding}
	updated, _ := editor.Update(registryKey("enter"))
	editor = updated.(operatorModel)
	view := ansi.Strip(editor.View())
	for _, want := range []string{"root · Root service", "● Running", "L3 · Field editor: autostart"} {
		if !strings.Contains(view, want) {
			t.Fatalf("config editor missing %q:\n%s", want, view)
		}
	}
	for _, retired := range []string{"SERVICE  ", "version unavailable", "actor:?", "L3 · Stack >", "L2 ·"} {
		if strings.Contains(view, retired) {
			t.Fatalf("config editor retained old chrome %q:\n%s", retired, view)
		}
	}

	logs := logsViewTestModel()
	logs.width, logs.height = 80, 24
	logs.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: logs.service, DisplayName: "Echo", Running: "yes", HealthStatus: "healthy"}}
	logs.pageSelections["detail"] = operatorPageSelection{Epoch: logs.epoch, Service: logs.service, Binding: logs.binding}
	logs.enterLogViewer()
	logView := ansi.Strip(logs.View())
	for _, want := range []string{"echo-service · Echo", "● Running", "L3 · Logs viewer"} {
		if !strings.Contains(logView, want) {
			t.Fatalf("logs viewer missing %q:\n%s", want, logView)
		}
	}
	for _, retired := range []string{"SERVICE  ", "version unavailable", "actor:?", "L3 · Stack >"} {
		if strings.Contains(logView, retired) {
			t.Fatalf("logs viewer retained old chrome %q:\n%s", retired, logView)
		}
	}
}
