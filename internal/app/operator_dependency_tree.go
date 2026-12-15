package app

import (
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"sort"
	"strings"
)

type dependencyTreeRow struct {
	ServiceID, Label string
	Cycle            bool
}

// Dependencies precede their consumers. Only admitted edges participate; missing
// nodes and recursion cycles are explicit rather than invented runtime state.
func dependencyTreeRows(nodes []api.OperatorNode, edges []api.OperatorEdge) []dependencyTreeRow {
	known := map[string]api.OperatorNode{}
	for _, node := range nodes {
		known[node.ServiceID] = node
	}
	parents := map[string][]string{}
	consumers := map[string]bool{}
	for _, edge := range edges {
		parents[edge.ToServiceID] = append(parents[edge.ToServiceID], edge.FromServiceID)
		consumers[edge.FromServiceID] = true
	}
	for id := range parents {
		sort.Strings(parents[id])
	}
	ids := make([]string, 0, len(known))
	for id := range known {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	rows := []dependencyTreeRow{}
	visited := map[string]bool{}
	path := map[string]bool{}
	var visit func(string, int)
	visit = func(id string, depth int) {
		prefix := strings.Repeat("  ", depth)
		if path[id] {
			rows = append(rows, dependencyTreeRow{id, prefix + "↻ " + id + " [cycle]", true})
			return
		}
		if visited[id] {
			rows = append(rows, dependencyTreeRow{id, prefix + "↪ " + id + " [shared dependency]", false})
			return
		}
		path[id] = true
		for _, dependency := range parents[id] {
			visit(dependency, depth+1)
		}
		delete(path, id)
		visited[id] = true
		node, ok := known[id]
		state := "?"
		if ok && node.Presence == "present" {
			state = "●"
		}
		suffix := ""
		if !ok {
			suffix = " [not in admitted page]"
		}
		rows = append(rows, dependencyTreeRow{id, prefix + state + " " + id + suffix, false})
	}
	// Start with consumers to retain the tree indentation, then disconnected nodes.
	for _, id := range ids {
		if !consumers[id] && !visited[id] {
			visit(id, 0)
		}
	}
	for _, id := range ids {
		if !visited[id] {
			visit(id, 0)
		}
	}
	return rows
}
