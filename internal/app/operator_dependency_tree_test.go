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
