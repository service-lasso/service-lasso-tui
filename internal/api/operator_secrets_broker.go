package api

import (
	"context"
	"encoding/json"
	"regexp"
)

// OperatorSecretsBrokerRow is a closed metadata row from the managed-secret
// inventory. It never contains a value, hash or prefix; every row is a
// reference plus the workspace services that consume it.
type OperatorSecretsBrokerRow struct {
	RowID      string   `json:"rowId"`
	Provider   string   `json:"provider"`
	Namespace  string   `json:"namespace"`
	Ref        string   `json:"ref"`
	Status     string   `json:"status"`
	ServiceIDs []string `json:"serviceIds"`
}

var (
	operatorBrokerRef      = regexp.MustCompile(`^[A-Za-z0-9@._-]+(?:/[A-Za-z0-9@._-]+)*$`)
	operatorBrokerProvider = regexp.MustCompile(`^[A-Za-z0-9@][A-Za-z0-9@._-]*$`)
)

func operatorSecretsBrokerRowValid(row OperatorSecretsBrokerRow) bool {
	if row.RowID != row.Ref || !operatorDisplay(row.Ref, 1024) || !operatorBrokerRef.MatchString(row.Ref) ||
		len(row.Provider) == 0 || len(row.Provider) > 128 || !operatorBrokerProvider.MatchString(row.Provider) ||
		len(row.Namespace) == 0 || len(row.Namespace) > 1024 || !operatorBrokerRef.MatchString(row.Namespace) ||
		!operatorEnum(row.Status, "present", "missing", "denied", "auth_required", "revoked",
			"reconnect_required", "config_error", "degraded", "disabled") {
		return false
	}
	// Core derives the namespace from the reference prefix.
	expected := row.Ref
	if at := lastSlash(row.Ref); at >= 0 {
		expected = row.Ref[:at]
	}
	if row.Namespace != expected || !operatorSortedServiceIDs(row.ServiceIDs, 256) {
		return false
	}
	return true
}

func lastSlash(value string) int {
	for i := len(value) - 1; i >= 0; i-- {
		if value[i] == '/' {
			return i
		}
	}
	return -1
}

func operatorSortedServiceIDs(values []string, max int) bool {
	if values == nil || len(values) > max {
		return false
	}
	seen := map[string]bool{}
	previous := ""
	for index, value := range values {
		if !OperatorServiceID(value) || seen[value] || index > 0 && value <= previous {
			return false
		}
		seen[value] = true
		previous = value
	}
	return true
}

func operatorSecretsBrokerRow(raw json.RawMessage) (OperatorSecretsBrokerRow, bool) {
	var row OperatorSecretsBrokerRow
	if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorSecretsBrokerRowValid(row) {
		return OperatorSecretsBrokerRow{}, false
	}
	return row, true
}

// OperatorSecretsBroker reads the read-only managed-secret inventory page.
func (c *Client) OperatorSecretsBroker(ctx context.Context, cursor *string) (OperatorPage[OperatorSecretsBrokerRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorSecretsBrokerRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorSecretsBrokerRow
	page, err := operatorRequest(ctx, c, "GET", "/secrets-broker"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorSecretsBrokerRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorSecretsBrokerRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorSecretsBrokerRow]{}, err
	}
	return OperatorPage[OperatorSecretsBrokerRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
