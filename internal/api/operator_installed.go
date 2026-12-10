package api

import (
	"context"
	"encoding/json"
	"regexp"
)

// OperatorInstalledRow represents a row in the Installed projection.
type OperatorInstalledRow struct {
	Kind             string  `json:"kind"`
	RowID            string  `json:"rowId"`
	ServiceID        string  `json:"serviceId"`
	DisplayName      string  `json:"displayName"`
	Role             string  `json:"role"`
	DeclaredVersion  string  `json:"declaredVersion"`
	Installed        bool    `json:"installed"`
	Configured       bool    `json:"configured"`
	Running          bool    `json:"running"`
	InstalledVersion *string `json:"installedVersion"`
}

var (
	operatorInstalledRole    = regexp.MustCompile(`^(service|provider)$`)
	operatorInstalledVersion = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`)
)

func operatorInstalledRowValid(row OperatorInstalledRow) bool {
	if row.Kind != "installed" || !OperatorID(row.RowID) || !OperatorServiceID(row.ServiceID) {
		return false
	}
	if !operatorDisplay(row.DisplayName, 128) {
		return false
	}
	if !operatorInstalledRole.MatchString(row.Role) {
		return false
	}
	if row.DeclaredVersion != "" && !operatorInstalledVersion.MatchString(row.DeclaredVersion) {
		return false
	}
	if row.InstalledVersion != nil && !operatorInstalledVersion.MatchString(*row.InstalledVersion) {
		return false
	}
	return true
}

// OperatorInstalled reads the Installed projection page from the Core v2 API.
func (c *Client) OperatorInstalled(ctx context.Context, cursor *string) (OperatorPage[OperatorInstalledRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorInstalledRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorInstalledRow
	page, err := operatorRequest(ctx, c, "GET", "/installed"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorInstalledRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			var row OperatorInstalledRow
			if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorInstalledRowValid(row) {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorInstalledRow]{}, err
	}
	return OperatorPage[OperatorInstalledRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
