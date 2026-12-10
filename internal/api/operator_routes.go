package api

import (
	"context"
	"encoding/json"
	"regexp"
)

// OperatorRoutesRow represents a row in the Routes projection.
type OperatorRoutesRow struct {
	Kind           string                `json:"kind"`
	RowID          string                `json:"rowId"`
	ServiceID      string                `json:"serviceId"`
	EndpointID     string                `json:"endpointId"`
	Label          string                `json:"label"`
	Provider       string                `json:"provider"`
	Protocol       *string               `json:"protocol"`
	Port           *int                  `json:"port"`
	IntentOnly     bool                  `json:"intentOnly"`
	RuntimeRunning bool                  `json:"runtimeRunning"`
	Traefik        *OperatorRouteTraefik `json:"traefik"`
}

// OperatorRouteTraefik describes Traefik-specific route metadata.
type OperatorRouteTraefik struct {
	RouterName  string `json:"routerName"`
	ServiceName string `json:"serviceName"`
	TLS         string `json:"tls"`
}

var (
	operatorRouteProvider = regexp.MustCompile(`^(traefik|unsupported)$`)
	operatorRouteTLS      = regexp.MustCompile(`^(enabled|disabled)$`)
)

func operatorRoutesRowValid(row OperatorRoutesRow) bool {
	if row.Kind != "route" || !OperatorID(row.RowID) || !OperatorServiceID(row.ServiceID) {
		return false
	}
	if row.EndpointID == "" || len(row.EndpointID) > 128 {
		return false
	}
	if !operatorRouteProvider.MatchString(row.Provider) {
		return false
	}
	if row.Protocol != nil && !operatorNetworkProtocol.MatchString(*row.Protocol) {
		return false
	}
	if row.Port != nil && (*row.Port < 0 || *row.Port > 65535) {
		return false
	}
	if row.Traefik != nil {
		if row.Traefik.RouterName == "" || len(row.Traefik.RouterName) > 128 ||
			row.Traefik.ServiceName == "" || len(row.Traefik.ServiceName) > 128 ||
			!operatorRouteTLS.MatchString(row.Traefik.TLS) {
			return false
		}
	}
	return true
}

// OperatorRoutes reads the Routes projection page from the Core v2 API.
func (c *Client) OperatorRoutes(ctx context.Context, cursor *string) (OperatorPage[OperatorRoutesRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorRoutesRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorRoutesRow
	page, err := operatorRequest(ctx, c, "GET", "/routes"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorRoutesRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			var row OperatorRoutesRow
			if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorRoutesRowValid(row) {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorRoutesRow]{}, err
	}
	return OperatorPage[OperatorRoutesRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
