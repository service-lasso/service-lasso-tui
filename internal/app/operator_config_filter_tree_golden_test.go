package app

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestConfigFilterTreeGoldenFrames(t *testing.T) {
	now := time.Date(2026, 12, 15, 2, 0, 0, 0, time.UTC)
	for _, theme := range []string{"dark", "light", "mono"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			t.Run(fmt.Sprintf("%s/%dx%d", theme, size[0], size[1]), func(t *testing.T) {
				t.Setenv("NO_COLOR", "")
				if theme == "mono" {
					t.Setenv("NO_COLOR", "1")
				}
				withForcedColor(t, theme != "mono")
				selected := OperatorThemeDark
				if theme == "light" {
					selected = OperatorThemeLight
				}
				if err := SetOperatorTheme(selected); err != nil {
					t.Fatal(err)
				}
				var frames []string
				for _, state := range []string{"config-modified", "config-diff", "dependencies", "graph", "filter"} {
					model := configWorkspaceFixture(t)
					model.width, model.height = size[0], size[1]
					model.observationClock = func() time.Time { return now }
					model.setObservation(model.observationScope(), observationPoll{Observed: now, Displayed: now})
					operations := []api.OperatorConfigOperation{{Op: "set", Selector: "enabled", Value: json.RawMessage(`true`)}}
					model.retainConfigOperations(operations)
					switch state {
					case "config-diff":
						model.draft = model.newConfigDraft()
						expires := "2099-12-15T02:00:00.000Z"
						id := "confirmation"
						phrase := "confirm config-patch " + strings.Repeat("a", 32)
						model.draft.Preview = &api.OperatorPreview{ActionID: "config_patch", PlanID: "plan", ServiceID: "root", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Availability: model.config.Availability, Targets: []string{"root"}, Effects: []string{"materialize_config"}, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
					case "dependencies":
						model.journey = "detail"
						model.detailTab = 1
						model.detail = &api.OperatorDetail{Summary: api.OperatorService{ServiceID: "root", DisplayName: "Root service"}, Dependencies: []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "root", Kind: "service", State: "satisfied"}}}
						model.acceptPageSelection(model.ticket())
						model.dependencyGraph = &operatorDependencyObservation{Scope: model.pageSelection(), Graph: operatorGraphState{Expiry: "2099-12-15T02:00:00.000Z", Complete: true, Edges: []api.OperatorEdge{{FromServiceID: "root", ToServiceID: "worker", Kind: "service", State: "blocked"}}}}
					case "graph":
						model.journey = "graph"
						model.service = ""
						model.navigationParent = nil
						model.row = 1
						model.graph = operatorGraphState{Snapshot: "graph", Expiry: "2099-12-15T02:00:00.000Z", Complete: true, Nodes: []api.OperatorNode{{ServiceID: "root", Presence: "present"}, {ServiceID: "db", Presence: "present"}, {ServiceID: "worker", Presence: "present"}}, Edges: []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "root", Kind: "service", State: "satisfied"}, {FromServiceID: "root", ToServiceID: "db", Kind: "service", State: "blocked"}, {FromServiceID: "root", ToServiceID: "worker", Kind: "service", State: "blocked"}}}
						model.acceptPageSelection(model.ticket())
					case "filter":
						model.beginListFilter()
						model.listFilter.Query = "enb"
						model.selectFilterMatch()
					}
					frame := model.View()
					lines := strings.Split(frame, "\n")
					if len(lines) != size[1] {
						t.Fatalf("%s height=%d", state, len(lines))
					}
					for _, line := range lines {
						if ansi.StringWidth(line) != size[0] {
							t.Fatalf("%s width=%d", state, ansi.StringWidth(line))
						}
					}
					frames = append(frames, "=== "+state+" ===\n"+frame)
				}
				teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(frames, "\n\n")))
			})
		}
	}
}
