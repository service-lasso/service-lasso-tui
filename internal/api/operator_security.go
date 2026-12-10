package api

import (
	"context"
	"encoding/json"
	"regexp"
)

type OperatorSecurityRow struct {
	RowID      string
	Policy     *OperatorSecurityPolicy
	Actor      *OperatorSecurityActor
	Group      *OperatorSecurityGroup
	Permission *OperatorSecurityPermission
	Provider   *OperatorSecurityProvider
}

type OperatorSecurityPolicy struct {
	Kind                    string `json:"kind"`
	RowID                   string `json:"rowId"`
	RemoteAuthRequired      bool   `json:"remoteAuthRequired"`
	TrustProxyHeaders       bool   `json:"trustProxyHeaders"`
	SSOEnabled              bool   `json:"ssoEnabled"`
	LocalTokenConfigured    bool   `json:"localTokenConfigured"`
	LocalOperatorConfigured bool   `json:"localOperatorConfigured"`
	ForceSSO                bool   `json:"forceSso"`
	FirstRunPending         bool   `json:"firstRunPending"`
	CredentialsAcknowledged bool   `json:"credentialsAcknowledged"`
}

type OperatorSecurityActor struct {
	Kind        string   `json:"kind"`
	RowID       string   `json:"rowId"`
	ActorKind   string   `json:"actorKind"`
	Permissions []string `json:"permissions"`
}

type OperatorSecurityGroup struct {
	Kind                string   `json:"kind"`
	RowID               string   `json:"rowId"`
	GroupID             string   `json:"groupId"`
	Label               string   `json:"label"`
	Permissions         []string `json:"permissions"`
	RequiredForRecovery bool     `json:"requiredForRecovery"`
}

type OperatorSecurityPermission struct {
	Kind         string   `json:"kind"`
	RowID        string   `json:"rowId"`
	PermissionID string   `json:"permissionId"`
	Label        string   `json:"label"`
	Markers      []string `json:"markers"`
}

type OperatorSecurityProvider struct {
	Kind         string `json:"kind"`
	RowID        string `json:"rowId"`
	ProviderKind string `json:"providerKind"`
}

var (
	operatorSecurityGroupID      = regexp.MustCompile(`^[a-z][a-z0-9-]{0,47}$`)
	operatorSecurityPermissionID = regexp.MustCompile(`^[a-z][a-z0-9-]{0,47}:[a-z][a-z0-9-]{0,47}$`)
	operatorSecurityLabel        = regexp.MustCompile(`^[A-Za-z][A-Za-z0-9 .()-]{0,127}$`)
)

func operatorSecurityPermissions(values []string, allowWildcard bool) bool {
	if allowWildcard && len(values) == 1 && values[0] == "*" {
		return true
	}
	if !operatorIDs(values, 128) {
		return false
	}
	for _, value := range values {
		if !operatorSecurityPermissionID.MatchString(value) {
			return false
		}
	}
	return true
}

func operatorSecurityRow(raw json.RawMessage) (OperatorSecurityRow, bool) {
	var header struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(raw, &header); err != nil {
		return OperatorSecurityRow{}, false
	}
	switch header.Kind {
	case "policy":
		var row OperatorSecurityPolicy
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && row.RowID == "runtime-policy" {
			return OperatorSecurityRow{RowID: row.RowID, Policy: &row}, true
		}
	case "current_actor":
		var row OperatorSecurityActor
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && row.RowID == "current-actor" &&
			operatorEnum(row.ActorKind, "local-root", "local-token", "zitadel") && operatorSecurityPermissions(row.Permissions, false) {
			return OperatorSecurityRow{RowID: row.RowID, Actor: &row}, true
		}
	case "group":
		var row OperatorSecurityGroup
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && row.RowID == "group-"+row.GroupID &&
			operatorSecurityGroupID.MatchString(row.GroupID) && operatorSecurityLabel.MatchString(row.Label) &&
			operatorSecurityPermissions(row.Permissions, row.GroupID == "owner") {
			return OperatorSecurityRow{RowID: row.RowID, Group: &row}, true
		}
	case "permission":
		var row OperatorSecurityPermission
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && row.RowID == "permission-"+row.PermissionID &&
			operatorSecurityPermissionID.MatchString(row.PermissionID) && operatorSecurityLabel.MatchString(row.Label) &&
			operatorUniqueEnum(row.Markers, 4, []string{"dangerous", "elevated", "recovery", "read-only"}) {
			return OperatorSecurityRow{RowID: row.RowID, Permission: &row}, true
		}
	case "provider":
		var row OperatorSecurityProvider
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && row.RowID == "provider-zitadel" && row.ProviderKind == "zitadel" {
			return OperatorSecurityRow{RowID: row.RowID, Provider: &row}, true
		}
	}
	return OperatorSecurityRow{}, false
}

func (c *Client) OperatorSecurity(ctx context.Context, cursor *string) (OperatorPage[OperatorSecurityRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorSecurityRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorSecurityRow
	page, err := operatorRequest(ctx, c, "GET", "/security"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorSecurityRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorSecurityRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorSecurityRow]{}, err
	}
	return OperatorPage[OperatorSecurityRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
