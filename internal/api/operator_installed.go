package api

import (
	"context"
)

// OperatorInstalledRow describes a discovered service and its lifecycle state.
type OperatorInstalledRow struct {
	RowID            string  `json:"rowId"`
	ServiceID        string  `json:"serviceId"`
	Name             string  `json:"name"`
	Role             string  `json:"role"`
	DeclaredVersion  *string `json:"declaredVersion"`
	InstalledVersion *string `json:"installedVersion"`
	Installed        bool    `json:"installed"`
	Configured       bool    `json:"configured"`
	Running          bool    `json:"running"`
}

func operatorInstalledRowValid(row OperatorInstalledRow) bool {
	return row.RowID == row.ServiceID && OperatorServiceID(row.ServiceID) &&
		operatorDisplay(row.Name, 128) && operatorEnum(row.Role, "service", "provider") &&
		(row.DeclaredVersion == nil || operatorDisplay(*row.DeclaredVersion, 128)) &&
		(row.InstalledVersion == nil || row.Installed && operatorDisplay(*row.InstalledVersion, 128))
}

// OperatorInstalled reads the Installed projection page from the Core v2 API.
func (c *Client) OperatorInstalled(ctx context.Context, cursor *string) (OperatorPage[OperatorInstalledRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorInstalledRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	return operatorRequest(ctx, c, "GET", "/installed"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[OperatorInstalledRow]) bool {
		return operatorPageRows(page, operatorInstalledRowValid)
	}, 200)
}
