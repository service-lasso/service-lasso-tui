package app

import (
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func TestDependencyTreeOrderCyclesAndMissing(t *testing.T) {
	nodes := []api.OperatorNode{{ServiceID: "app", Presence: "present"}, {ServiceID: "db", Presence: "present"}}
	rows := dependencyTreeRows(nodes, []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "app"}})
	if len(rows) != 2 || rows[0].ServiceID != "db" || rows[1].ServiceID != "app" {
		t.Fatalf("dependency must precede consumer: %#v", rows)
	}
	rows = dependencyTreeRows(nodes, []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "app"}, {FromServiceID: "app", ToServiceID: "db"}, {FromServiceID: "missing", ToServiceID: "app"}})
	cycles, missing := 0, false
	for _, row := range rows {
		if row.Cycle {
			cycles++
		}
		if strings.Contains(row.Label, "not in admitted page") {
			missing = true
		}
	}
	if cycles != 1 || !missing {
		t.Fatalf("cycle=%d missing=%v", cycles, missing)
	}
}

func TestDependencyTreePreservesSharedEdges(t *testing.T) {
	nodes := []api.OperatorNode{{ServiceID: "app"}, {ServiceID: "worker"}, {ServiceID: "db"}}
	rows := dependencyTreeRows(nodes, []api.OperatorEdge{{FromServiceID: "db", ToServiceID: "app"}, {FromServiceID: "db", ToServiceID: "worker"}})
	references := 0
	services := map[string]int{}
	for _, row := range rows {
		services[row.ServiceID]++
		if strings.Contains(row.Label, "shared dependency") {
			references++
		}
	}
	if references != 1 || services["db"] != 2 || services["app"] != 1 || services["worker"] != 1 {
		t.Fatalf("shared edges lost or unrelated rows duplicated: %#v", rows)
	}
}
