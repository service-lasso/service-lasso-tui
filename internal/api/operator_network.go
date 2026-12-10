package api

import (
	"context"
	"encoding/json"
	"regexp"
)

// OperatorNetworkRow represents a row in the Network projection.
type OperatorNetworkRow struct {
	Kind       string  `json:"kind"`
	RowID      string  `json:"rowId"`
	ServiceID  string  `json:"serviceId"`
	EndpointID string  `json:"endpointId"`
	Label      string  `json:"label"`
	Protocol   *string `json:"protocol"`
	Port       *int    `json:"port"`
	Exposure   *string `json:"exposure"`
	Allocated  bool    `json:"allocated"`
}

var (
	operatorNetworkProtocol = regexp.MustCompile(`^(http|https|tcp|udp|grpc|ws|wss)$`)
	operatorNetworkExposure = regexp.MustCompile(`^(public|private|loopback|none)$`)
	operatorNetworkLabel    = regexp.MustCompile(`^[A-Za-z][A-Za-z0-9 .()-]{0,127}$`)
)

func operatorNetworkRowValid(row OperatorNetworkRow) bool {
	if row.Kind != "endpoint" || !OperatorID(row.RowID) || !OperatorServiceID(row.ServiceID) {
		return false
	}
	if row.EndpointID == "" || len(row.EndpointID) > 128 {
		return false
	}
	if row.Label != "" && !operatorNetworkLabel.MatchString(row.Label) {
		return false
	}
	if row.Protocol != nil && !operatorNetworkProtocol.MatchString(*row.Protocol) {
		return false
	}
	if row.Exposure != nil && !operatorNetworkExposure.MatchString(*row.Exposure) {
		return false
	}
	if row.Port != nil && (*row.Port < 0 || *row.Port > 65535) {
		return false
	}
	return true
}

// OperatorNetwork reads the Network projection page from the Core v2 API.
func (c *Client) OperatorNetwork(ctx context.Context, cursor *string) (OperatorPage[OperatorNetworkRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorNetworkRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorNetworkRow
	page, err := operatorRequest(ctx, c, "GET", "/network"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorNetworkRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			var row OperatorNetworkRow
			if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorNetworkRowValid(row) {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorNetworkRow]{}, err
	}
	return OperatorPage[OperatorNetworkRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
