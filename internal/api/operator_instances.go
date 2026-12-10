package api

import (
	"context"
	"encoding/json"
	"net"
	"net/url"
	"regexp"
	"strings"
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
	_, ok := operatorInstanceOrigin(value)
	return ok
}

// operatorInstanceOrigin admits only an unambiguous loopback HTTP(S) origin and
// returns its normalised scheme, host and port for comparison. It never reads or
// carries a credential.
func operatorInstanceOrigin(value string) (string, bool) {
	if !operatorDisplay(value, 2048) {
		return "", false
	}
	parsed, err := url.Parse(value)
	if err != nil || parsed.User != nil || parsed.Path != "" && parsed.Path != "/" ||
		parsed.RawQuery != "" || parsed.Fragment != "" {
		return "", false
	}
	scheme := strings.ToLower(parsed.Scheme)
	if scheme != "http" && scheme != "https" {
		return "", false
	}
	host := strings.ToLower(parsed.Hostname())
	if !isLoopbackHost(host) {
		return "", false
	}
	port := parsed.Port()
	if port == "" {
		if scheme == "https" {
			port = "443"
		} else {
			port = "80"
		}
	}
	return scheme + "://" + net.JoinHostPort(host, port), true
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
