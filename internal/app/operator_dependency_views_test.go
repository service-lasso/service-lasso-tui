package app

import (
	"strings"
	"testing"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func graphWorkspaceFixture(t *testing.T) operatorModel {
	model := configWorkspaceFixture(t)
	model.journey = "graph"
	model.service = ""
	model.navigationParent = nil
	model.row = 0
	model.graph = operatorGraphState{Snapshot: "graph", Expiry: "2099-12-15T02:00:00.000Z", Complete: true, Nodes: []api.OperatorNode{{ServiceID: "app", Presence: "present"}, {ServiceID: "db", Presence: "present"}}, Edges: []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "app", Kind: "service", State: "satisfied"}}}
	model.acceptPageSelection(model.ticket())
	return model
}
func TestStackGraphEnterAndEscapeRetainTreeRow(t *testing.T) {
	model := graphWorkspaceFixture(t)
	if !strings.Contains(model.operatorTabs(116), "Graph") {
		t.Fatal("Stack Graph peer missing")
	}
	selected := model.graphTreeRows()[model.row].ServiceID
	updated, command := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if command == nil || model.navigationLevel() != 2 || model.service != selected || model.journey != "detail" {
		t.Fatal("Graph Enter did not open selected admitted service")
	}
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 1 || model.journey != "graph" || model.row != 0 || model.service != "" {
		t.Fatal("Graph L2 Escape lost source peer/row")
	}
}
func TestGraphMissingNodeNeverNavigates(t *testing.T) {
	model := graphWorkspaceFixture(t)
	model.graph.Nodes = model.graph.Nodes[:1]
	if model.graphTreeRows()[0].ServiceID != "db" {
		t.Fatal("fixture")
	}
	updated, command := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if command != nil || model.navigationLevel() != 1 || model.service != "" || model.warning == "" {
		t.Fatal("missing dependency navigated as a present service")
	}
}
func TestGraphStateOnlyUsesUnexpiredSameActorOverview(t *testing.T) {
	for _, state := range []string{"current", "expired", "other-actor"} {
		t.Run(state, func(t *testing.T) {
			model := graphWorkspaceFixture(t)
			service := operatorJourneyService("db")
			service.Running = "yes"
			model.services = operatorPageState[api.OperatorService]{Snapshot: "services", Expiry: "2099-12-15T02:00:00.000Z", Rows: []api.OperatorService{service}}
			selection := model.pageSelection()
			selection.Service = ""
			selection.Filter = "all"
			if state == "expired" {
				model.services.Expiry = "2000-01-01T00:00:00.000Z"
			}
			if state == "other-actor" {
				selection.Binding = selectedOperatorTestContext("b")
			}
			model.pageSelections["overview"] = selection
			label := model.graphTreeRows()[0].Label
			if (state == "current") != strings.Contains(label, "running") || state != "current" && !strings.HasPrefix(strings.TrimSpace(label), "? ") {
				t.Fatalf("state leaked or disappeared: %s", label)
			}
		})
	}
}
func TestServiceDependenciesDistinguishUnavailableDependents(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.journey = "detail"
	model.detailTab = 1
	model.detail = &api.OperatorDetail{Dependencies: []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "root", State: "satisfied"}}}
	model.acceptPageSelection(model.ticket())
	rows := strings.Join(model.dependencySectionRows(), "\n")
	if !strings.Contains(rows, "Depends on") || !strings.Contains(rows, "db [satisfied]") || !strings.Contains(rows, "Unknown") {
		t.Fatal(rows)
	}
	model.dependencyGraph = &operatorDependencyObservation{Scope: model.pageSelection(), Graph: operatorGraphState{Expiry: "2099-12-15T02:00:00.000Z", Complete: true, Edges: []api.OperatorEdge{{FromServiceID: "root", ToServiceID: "worker", State: "blocked"}}}}
	rows = strings.Join(model.dependencySectionRows(), "\n")
	if !strings.Contains(rows, "worker [blocked]") {
		t.Fatal(rows)
	}
}

func TestConfigAndDependencyChromeHonorsASCIIMode(t *testing.T) {
	previous := operatorASCII
	SetOperatorASCII(true)
	defer SetOperatorASCII(previous)
	config := configWorkspaceFixture(t)
	config.config.Fields[0].Selector = "monitoring.enabled"
	graph := graphWorkspaceFixture(t)
	graph.graph.Edges = append(graph.graph.Edges, api.OperatorEdge{FromServiceID: "app", ToServiceID: "db", Kind: "service", State: "blocked"})
	dependencies := configWorkspaceFixture(t)
	dependencies.journey = "detail"
	dependencies.detailTab = 1
	dependencies.detail = &api.OperatorDetail{Summary: operatorJourneyService("root"), Dependencies: []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "root", Kind: "service", State: "satisfied"}}}
	dependencies.acceptPageSelection(dependencies.ticket())
	for _, model := range []operatorModel{config, graph, dependencies} {
		if strings.ContainsAny(model.View(), "↻↪▸├┬┴┤┼") {
			t.Fatal("new tree chrome escaped ASCII fallback")
		}
	}
}

func TestStackPeersDoNotDuplicateRootBreadcrumb(t *testing.T) {
	model := graphWorkspaceFixture(t)
	model.journey = "overview"
	model.acceptPageSelection(model.ticket())
	if model.navigationBreadcrumb() != "L1 · Stack" {
		t.Fatal(model.navigationBreadcrumb())
	}
	model.journey = "graph"
	model.acceptPageSelection(model.ticket())
	if model.navigationBreadcrumb() != "L1 · Stack > Graph" {
		t.Fatal(model.navigationBreadcrumb())
	}
}
