package api

import (
	"context"
)

// OperatorRoutesRow describes public metadata about an effective route.
type OperatorRoutesRow struct {
	RowID          string                `json:"rowId"`
	ServiceID      string                `json:"serviceId"`
	EndpointID     string                `json:"endpointId"`
	Label          string                `json:"label"`
	Kind           string                `json:"kind"`
	Provider       string                `json:"provider"`
	ConfigSource   string                `json:"configSource"`
	State          string                `json:"state"`
	Protocol       *string               `json:"protocol"`
	Port           *int                  `json:"port"`
	Exposure       string                `json:"exposure"`
	RuntimeRunning bool                  `json:"runtimeRunning"`
	IntentOnly     bool                  `json:"intentOnly"`
	Traefik        *OperatorRouteTraefik `json:"traefik"`
}

// OperatorRouteTraefik describes Traefik routing intent.
type OperatorRouteTraefik struct {
	RouterName  string   `json:"routerName"`
	ServiceName string   `json:"serviceName"`
	TLS         string   `json:"tls"`
	EntryPoints []string `json:"entryPoints"`
}

func operatorRoutesRowValid(row OperatorRoutesRow) bool {
	if !OperatorID(row.RowID) || !OperatorServiceID(row.ServiceID) ||
		!operatorAdminEndpointValid(row.EndpointID, 128) || !operatorDisplay(row.Label, 128) ||
		!operatorEnum(row.Kind, "network", "url", "mount", "device") ||
		!operatorEnum(row.Provider, "service-lasso-runtime", "traefik", "unsupported", "unavailable") ||
		!operatorEnum(row.ConfigSource, "service-manifest", "runtime-default", "generated-config", "unavailable", "invalid") ||
		!operatorEnum(row.State, "active", "pending", "degraded", "invalid", "unavailable", "unknown") ||
		!operatorAdminProtocolValid(row.Protocol) || !operatorAdminPortValid(row.Port) ||
		!operatorEnum(row.Exposure, "local", "lan", "public") || row.IntentOnly != (row.Traefik != nil) {
		return false
	}
	if row.Traefik == nil {
		return true
	}
	if !operatorAdminEndpointValid(row.Traefik.RouterName, 300) ||
		!operatorAdminEndpointValid(row.Traefik.ServiceName, 300) ||
		!operatorEnum(row.Traefik.TLS, "enabled", "disabled") {
		return false
	}
	for _, entryPoint := range row.Traefik.EntryPoints {
		if len(entryPoint) > 128 || !operatorServiceGrammar.MatchString(entryPoint) {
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
	return operatorRequest(ctx, c, "GET", "/routes"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[OperatorRoutesRow]) bool {
		return operatorPageRows(page, operatorRoutesRowValid)
	}, 200)
}
