package api

import (
	"context"
	"regexp"
)

// OperatorNetworkRow describes one endpoint and its observed allocation.
type OperatorNetworkRow struct {
	RowID        string               `json:"rowId"`
	ServiceID    string               `json:"serviceId"`
	EndpointID   string               `json:"endpointId"`
	Label        string               `json:"label"`
	Kind         string               `json:"kind"`
	Protocol     *string              `json:"protocol"`
	Port         *int                 `json:"port"`
	Exposure     string               `json:"exposure"`
	Source       string               `json:"source"`
	Allocated    bool                 `json:"allocated"`
	Availability OperatorAvailability `json:"availability"`
}

var operatorAdminEndpointID = regexp.MustCompile(`^(?:[A-Za-z0-9][A-Za-z0-9._:-]*|~[0-9]+)$`)

func operatorAdminEndpointValid(value string, maxBytes int) bool {
	return len(value) <= maxBytes && operatorAdminEndpointID.MatchString(value)
}

func operatorAdminProtocolValid(protocol *string) bool {
	return protocol == nil || operatorEnum(*protocol, "http", "https", "tcp", "udp")
}

func operatorAdminPortValid(port *int) bool {
	return port == nil || (*port >= 1 && *port <= 65535)
}

func operatorNetworkRowValid(row OperatorNetworkRow) bool {
	return OperatorID(row.RowID) && OperatorServiceID(row.ServiceID) &&
		operatorAdminEndpointValid(row.EndpointID, 128) && operatorDisplay(row.Label, 128) &&
		operatorEnum(row.Kind, "network", "url", "mount", "device", "health") &&
		operatorAdminProtocolValid(row.Protocol) && operatorAdminPortValid(row.Port) &&
		operatorEnum(row.Exposure, "local", "lan", "public") &&
		operatorEnum(row.Source, "manifest.endpoints", "manifest.ports", "manifest.urls", "manifest.portmapping", "healthcheck") &&
		row.Availability.Valid() && row.Availability.Supported && row.Availability.Available == row.Allocated &&
		(!row.Allocated || row.Port != nil) &&
		(row.Allocated || *row.Availability.ReasonCode == "dependency_blocked")
}

// OperatorNetwork reads the Network projection page from the Core v2 API.
func (c *Client) OperatorNetwork(ctx context.Context, cursor *string) (OperatorPage[OperatorNetworkRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorNetworkRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	return operatorRequest(ctx, c, "GET", "/network"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[OperatorNetworkRow]) bool {
		return operatorPageRows(page, operatorNetworkRowValid)
	}, 200)
}
