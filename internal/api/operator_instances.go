package api

import (
	"context"
	"encoding/json"
	"net/url"
	"regexp"
)

// OperatorInstanceRow is one local runtime instance from the host registry.
// BaseURL is a loopback origin only when Core can prove an unambiguous
// endpoint; otherwise it is nil and the row is informational.
type OperatorInstanceRow struct {
	ID       string  `json:"id"`
	Name     string  `json:"name"`
	BaseURL  *string `json:"baseUrl"`
	Status   string  `json:"status"`
	LastSeen *string `json:"lastSeen"`
}

var operatorInstanceID = regexp.MustCompile(`^sl_[a-f0-9]{16}$`)

func operatorInstanceBaseURL(value string) bool {
	if !operatorDisplay(value, 2048) {
		return false
	}
	parsed, err := url.Parse(value)
	if err != nil || parsed.User != nil || parsed.Path != "" && parsed.Path != "/" ||
		parsed.RawQuery != "" || parsed.Fragment != "" || !operatorEnum(parsed.Scheme, "http", "https") {
		return false
	}
	host := parsed.Hostname()
	if host == "localhost" || host == "::1" || host == "[::1]" {
		return true
	}
	return operatorLoopbackIPv4(host)
}

func operatorLoopbackIPv4(host string) bool {
	if len(host) < 7 || host[:4] != "127." {
		return false
	}
	parts := 0
	component := 0
	digits := 0
	for _, r := range host {
		switch {
		case r == '.':
			if digits == 0 || digits > 3 || component > 255 {
				return false
			}
			parts++
			component, digits = 0, 0
		case r >= '0' && r <= '9':
			component = component*10 + int(r-'0')
			digits++
		default:
			return false
		}
	}
	return parts == 3 && digits > 0 && digits <= 3 && component <= 255
}

func operatorInstanceRowValid(row OperatorInstanceRow) bool {
	if !operatorInstanceID.MatchString(row.ID) || !operatorDisplay(row.Name, 256) || row.Name == "" ||
		!operatorEnum(row.Status, "active", "stale", "unknown") {
		return false
	}
	if row.BaseURL != nil && !operatorInstanceBaseURL(*row.BaseURL) {
		return false
	}
	return row.LastSeen == nil || OperatorTime(*row.LastSeen)
}

func operatorInstanceRow(raw json.RawMessage) (OperatorInstanceRow, bool) {
	var row OperatorInstanceRow
	if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorInstanceRowValid(row) {
		return OperatorInstanceRow{}, false
	}
	return row, true
}

// OperatorInstances reads the local runtime instance registry page.
func (c *Client) OperatorInstances(ctx context.Context, cursor *string) (OperatorPage[OperatorInstanceRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorInstanceRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorInstanceRow
	page, err := operatorRequest(ctx, c, "GET", "/instances"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorInstanceRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorInstanceRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorInstanceRow]{}, err
	}
	return OperatorPage[OperatorInstanceRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
