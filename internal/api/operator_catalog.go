package api

import (
	"context"
	"encoding/json"
	"net/url"
	"regexp"
	"slices"
)

// OperatorCatalogRow lists one approved catalog package and its registration
// state. Installed describes catalog registration, not a running service.
type OperatorCatalogRow struct {
	RowID            string  `json:"rowId"`
	PackageID        string  `json:"packageId"`
	DisplayName      string  `json:"displayName"`
	Category         string  `json:"category"`
	Approved         bool    `json:"approved"`
	Installed        bool    `json:"installed"`
	ServiceID        *string `json:"serviceId"`
	InstalledVersion *string `json:"installedVersion"`
}

// OperatorCatalogSelection is the specific release and destination Core
// resolved for an install. It discloses only public provenance.
type OperatorCatalogSelection struct {
	PackageID      string `json:"packageId"`
	Version        string `json:"version"`
	AssetName      string `json:"assetName"`
	Source         string `json:"source"`
	SHA256         string `json:"sha256"`
	ServiceID      string `json:"serviceId"`
	ServiceVersion string `json:"serviceVersion"`
}

// OperatorCatalogAvailability is the install preflight for one package.
type OperatorCatalogAvailability struct {
	ActionID           string                   `json:"actionId"`
	ExpectedRevision   string                   `json:"expectedRevision"`
	Selection          OperatorCatalogSelection `json:"selection"`
	Availability       OperatorAvailability     `json:"availability"`
	ConfirmationPolicy string                   `json:"confirmationPolicy"`
}

// OperatorCatalogPreview is the bound, expiring install plan. It is distinct
// from the generic service preview because Core reports catalog provenance and
// the catalog effect instead of a service definition revision.
type OperatorCatalogPreview struct {
	Scope            string                   `json:"scope"`
	ActionID         string                   `json:"actionId"`
	PlanID           string                   `json:"planId"`
	ExpectedRevision string                   `json:"expectedRevision"`
	Generation       string                   `json:"generation"`
	Selection        OperatorCatalogSelection `json:"selection"`
	Targets          []string                 `json:"targets"`
	Effects          []string                 `json:"effects"`
	Confirmation     OperatorConfirmation     `json:"confirmation"`
	ExpiresAt        string                   `json:"expiresAt"`
}

var (
	operatorPackageID     = regexp.MustCompile(`^@?[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`)
	operatorCatalogSource = regexp.MustCompile(`^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`)
	operatorCatalogSHA256 = regexp.MustCompile(`^[a-f0-9]{64}$`)
)

func operatorCatalogRowValid(row OperatorCatalogRow) bool {
	if row.RowID != row.PackageID || !operatorPackageID.MatchString(row.PackageID) || !row.Approved ||
		!operatorDisplay(row.DisplayName, 256) || row.DisplayName == "" ||
		!operatorDisplay(row.Category, 128) || row.Category == "" {
		return false
	}
	if row.Installed {
		return row.ServiceID != nil && OperatorServiceID(*row.ServiceID) &&
			(row.InstalledVersion == nil || operatorDisplay(*row.InstalledVersion, 128) && *row.InstalledVersion != "")
	}
	return row.ServiceID == nil && row.InstalledVersion == nil
}

func operatorCatalogSelectionValid(selection OperatorCatalogSelection) bool {
	return operatorPackageID.MatchString(selection.PackageID) &&
		operatorFactoryVersion(selection.Version) && operatorFactoryVersion(selection.AssetName) &&
		operatorCatalogSource.MatchString(selection.Source) &&
		operatorCatalogSHA256.MatchString(selection.SHA256) &&
		OperatorServiceID(selection.ServiceID) && operatorFactoryVersion(selection.ServiceVersion)
}

func operatorFactoryVersion(value string) bool {
	return operatorDisplay(value, 256) && value != ""
}

func operatorCatalogAvailabilityValid(a OperatorCatalogAvailability) bool {
	return a.ActionID == "service_install" && OperatorID(a.ExpectedRevision) &&
		operatorCatalogSelectionValid(a.Selection) && a.Availability.Valid() &&
		a.ConfirmationPolicy == "required"
}

func operatorCatalogPreviewValid(p OperatorCatalogPreview) bool {
	if p.Scope != "catalog" || p.ActionID != "service_install" || !OperatorID(p.PlanID) ||
		!OperatorID(p.ExpectedRevision) || !OperatorID(p.Generation) || !operatorCatalogSelectionValid(p.Selection) ||
		!operatorServiceIDs(p.Targets, 256) || len(p.Targets) != 1 || p.Targets[0] != p.Selection.ServiceID ||
		!operatorUniqueEnum(p.Effects, 128, []string{"catalog_install"}) || len(p.Effects) != 1 ||
		!OperatorTime(p.ExpiresAt) {
		return false
	}
	c := p.Confirmation
	if !c.Required || c.ID == nil || !OperatorID(*c.ID) || c.PhraseKey == nil || !operatorPhrase(p.ActionID, *c.PhraseKey) ||
		c.ExpiresAt == nil || !OperatorTime(*c.ExpiresAt) || *c.ExpiresAt > p.ExpiresAt {
		return false
	}
	return true
}

func OperatorCatalogConfirmationValid(preview OperatorCatalogPreview, response string) bool {
	return operatorCatalogPreviewValid(preview) && preview.Confirmation.PhraseKey != nil &&
		response == *preview.Confirmation.PhraseKey && operatorDisplay(response, 128)
}

func operatorCatalogRow(raw json.RawMessage) (OperatorCatalogRow, bool) {
	var row OperatorCatalogRow
	if decodeOperator(raw, &row, OperatorResponseBytes) != nil || !operatorCatalogRowValid(row) {
		return OperatorCatalogRow{}, false
	}
	return row, true
}

// OperatorCatalog reads the approved package page from the Core v2 API.
func (c *Client) OperatorCatalog(ctx context.Context, cursor *string) (OperatorPage[OperatorCatalogRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorCatalogRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorCatalogRow
	page, err := operatorRequest(ctx, c, "GET", "/catalog"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorCatalogRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorCatalogRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorCatalogRow]{}, err
	}
	return OperatorPage[OperatorCatalogRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}

func operatorCatalogInstallPath(packageID, mode string) (string, error) {
	if !operatorPackageID.MatchString(packageID) {
		return "", &OperatorPublicError{Code: "invalid_request"}
	}
	return "/catalog/" + url.PathEscape(packageID) + "/install/" + mode, nil
}

// OperatorCatalogAvailability reads the install preflight for one package.
func (c *Client) OperatorCatalogAvailability(ctx context.Context, packageID string) (OperatorCatalogAvailability, error) {
	path, err := operatorCatalogInstallPath(packageID, "availability")
	if err != nil {
		return OperatorCatalogAvailability{}, err
	}
	return operatorRequest(ctx, c, "GET", path, nil, func(a OperatorCatalogAvailability) bool {
		return operatorCatalogAvailabilityValid(a) && a.Selection.PackageID == packageID
	}, 200)
}

// OperatorCatalogPreview binds the currently selected release into an expiring
// install plan. It never executes.
func (c *Client) OperatorCatalogPreview(ctx context.Context, packageID, expectedRevision string) (OperatorCatalogPreview, error) {
	path, err := operatorCatalogInstallPath(packageID, "preview")
	if err != nil {
		return OperatorCatalogPreview{}, err
	}
	if !OperatorID(expectedRevision) {
		return OperatorCatalogPreview{}, &OperatorPublicError{Code: "invalid_request"}
	}
	body := struct {
		ExpectedRevision string `json:"expectedRevision"`
	}{ExpectedRevision: expectedRevision}
	return operatorRequest(ctx, c, "POST", path, body, func(p OperatorCatalogPreview) bool {
		return operatorCatalogPreviewValid(p) && p.Selection.PackageID == packageID && p.ExpectedRevision == expectedRevision
	}, 200)
}

// OperatorCatalogExecute submits exactly one confirmed install. Core owns the
// durable operation and idempotent replay by key.
func (c *Client) OperatorCatalogExecute(ctx context.Context, request OperatorExecuteRequest, preview OperatorCatalogPreview) (OperatorSubmission, error) {
	path, err := operatorCatalogInstallPath(preview.Selection.PackageID, "execute")
	if err != nil {
		return OperatorSubmission{}, err
	}
	if !operatorCatalogPreviewValid(preview) || request.PlanID != preview.PlanID ||
		request.ExpectedRevision != preview.ExpectedRevision || !operatorIdempotency.MatchString(request.IdempotencyKey) ||
		request.ConfirmationID == nil || *request.ConfirmationID != *preview.Confirmation.ID ||
		request.ConfirmationResponse == nil || !OperatorCatalogConfirmationValid(preview, *request.ConfirmationResponse) {
		return OperatorSubmission{}, &OperatorPublicError{Code: "invalid_request"}
	}
	body := struct {
		PlanID               string `json:"planId"`
		ExpectedRevision     string `json:"expectedRevision"`
		IdempotencyKey       string `json:"idempotencyKey"`
		ConfirmationID       string `json:"confirmationId"`
		ConfirmationResponse string `json:"confirmationResponse"`
	}{
		PlanID: request.PlanID, ExpectedRevision: request.ExpectedRevision, IdempotencyKey: request.IdempotencyKey,
		ConfirmationID: *request.ConfirmationID, ConfirmationResponse: *request.ConfirmationResponse,
	}
	return operatorRequest(ctx, c, "POST", path, body, func(s OperatorSubmission) bool {
		return s.Kind == "accepted" && s.Result == nil && s.Operation.Valid() && s.Operation.Scope == "" &&
			s.Operation.ActionID == "service_install" && s.Operation.ServiceID == preview.Selection.ServiceID &&
			slices.Contains(s.Operation.Targets, preview.Selection.ServiceID)
	}, 200, 202)
}
