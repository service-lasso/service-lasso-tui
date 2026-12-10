package api

import (
	"context"
	"encoding/json"
	"regexp"
)

// OperatorMcpRow represents a row in the MCP projection.
// Each row contains status, a tool, a resource, or a resource template.
type OperatorMcpRow struct {
	RowID    string
	Status   *OperatorMcpStatus
	Tool     *OperatorMcpTool
	Resource *OperatorMcpResource
}

// OperatorMcpStatus describes the MCP transport mode and capability summary.
type OperatorMcpStatus struct {
	Kind                       string `json:"kind"`
	RowID                      string `json:"rowId"`
	Mode                       string `json:"mode"`
	Enabled                    bool   `json:"enabled"`
	GuardedToolsAvailable      bool   `json:"guardedToolsAvailable"`
	DurableOperationsAvailable bool   `json:"durableOperationsAvailable"`
}

// OperatorMcpTool describes an advertised MCP tool.
type OperatorMcpTool struct {
	Kind  string `json:"kind"`
	RowID string `json:"rowId"`
	Name  string `json:"name"`
}

// OperatorMcpResource describes an advertised MCP resource or resource template.
type OperatorMcpResource struct {
	Kind  string `json:"kind"`
	RowID string `json:"rowId"`
	Name  string `json:"name"`
}

var (
	operatorMcpMode = regexp.MustCompile(`^(disabled|read-only|guarded)$`)
	operatorMcpName = regexp.MustCompile(`^[A-Za-z][A-Za-z0-9 _.-]{0,127}$`)
)

func operatorMcpRow(raw json.RawMessage) (OperatorMcpRow, bool) {
	var header struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(raw, &header); err != nil {
		return OperatorMcpRow{}, false
	}
	switch header.Kind {
	case "status":
		var row OperatorMcpStatus
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil &&
			row.RowID == "mcp-status" && operatorMcpMode.MatchString(row.Mode) {
			return OperatorMcpRow{RowID: row.RowID, Status: &row}, true
		}
	case "tool":
		var row OperatorMcpTool
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil &&
			operatorMcpName.MatchString(row.Name) && OperatorID(row.RowID) {
			return OperatorMcpRow{RowID: row.RowID, Tool: &row}, true
		}
	case "resource", "resource_template":
		var row OperatorMcpResource
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil &&
			operatorMcpName.MatchString(row.Name) && OperatorID(row.RowID) {
			return OperatorMcpRow{RowID: row.RowID, Resource: &row}, true
		}
	}
	return OperatorMcpRow{}, false
}

// OperatorMcp reads the MCP projection page from the Core v2 API.
func (c *Client) OperatorMcp(ctx context.Context, cursor *string) (OperatorPage[OperatorMcpRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorMcpRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorMcpRow
	page, err := operatorRequest(ctx, c, "GET", "/mcp"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorMcpRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorMcpRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorMcpRow]{}, err
	}
	return OperatorPage[OperatorMcpRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
