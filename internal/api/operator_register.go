package api

import (
	"context"
	"errors"
	"regexp"
	"slices"
)

// OperatorRegisterAllowlistEntry is one public approved release repository.
// Core discloses repository names only, never credentials or download paths.
type OperatorRegisterAllowlistEntry struct {
	Repo string `json:"repo"`
}

// OperatorRegisterAvailability is the released-service registration preflight.
// The policy revision binds a later preview and execute.
type OperatorRegisterAvailability struct {
	Availability     OperatorAvailability             `json:"availability"`
	ExpectedRevision string                           `json:"expectedRevision"`
	Allowlist        []OperatorRegisterAllowlistEntry `json:"allowlist"`
}

// OperatorRegisterSelection is the public release identity Core resolved for a
// preview. It is server-held and cannot be replaced by an execute request.
type OperatorRegisterSelection struct {
	Repo                   string `json:"repo"`
	Tag                    string `json:"tag"`
	ExpectedCommit         string `json:"expectedCommit"`
	ExpectedManifestSha256 string `json:"expectedManifestSha256"`
	TargetServiceID        string `json:"targetServiceId"`
}

// OperatorRegisterConfirmation mirrors the guarded confirmation Core issues for
// registration. Unlike the generic preview it carries no separate expiry.
type OperatorRegisterConfirmation struct {
	Required  bool    `json:"required"`
	ID        *string `json:"id"`
	PhraseKey *string `json:"phraseKey"`
}

// OperatorRegisterPreview is the bound, expiring registration plan. It never
// executes on its own.
type OperatorRegisterPreview struct {
	PlanID           string                       `json:"planId"`
	ExpectedRevision string                       `json:"expectedRevision"`
	Selection        OperatorRegisterSelection    `json:"selection"`
	Confirmation     OperatorRegisterConfirmation `json:"confirmation"`
	ExpiresAt        string                       `json:"expiresAt"`
}

// OperatorRegisterPreviewRequest carries the exact selection fields Core admits.
type OperatorRegisterPreviewRequest struct {
	ExpectedRevision       string
	Repo                   string
	Tag                    string
	ExpectedCommit         string
	ExpectedManifestSha256 string
}

var (
	operatorRegisterRepo   = regexp.MustCompile(`^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`)
	operatorRegisterTag    = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._/-]{0,127}$`)
	operatorRegisterCommit = regexp.MustCompile(`^[a-f0-9]{40}$`)
	operatorRegisterSHA256 = regexp.MustCompile(`^[a-f0-9]{64}$`)
)

func OperatorRegisterRepoValid(repo string) bool {
	return len(repo) <= 200 && operatorRegisterRepo.MatchString(repo)
}

func OperatorRegisterTagValid(tag string) bool {
	return operatorRegisterTag.MatchString(tag)
}

func OperatorRegisterCommitValid(commit string) bool {
	return operatorRegisterCommit.MatchString(commit)
}

func OperatorRegisterSHA256Valid(digest string) bool {
	return operatorRegisterSHA256.MatchString(digest)
}

func operatorRegisterAllowlistValid(rows []OperatorRegisterAllowlistEntry) bool {
	if rows == nil || len(rows) > 256 {
		return false
	}
	seen := map[string]bool{}
	for _, row := range rows {
		if !OperatorRegisterRepoValid(row.Repo) || seen[row.Repo] {
			return false
		}
		seen[row.Repo] = true
	}
	return true
}

// OperatorRegisterAllowlistContains reports whether Core approved the repository
// in the supplied availability. It is a local preflight only; Core re-checks.
func OperatorRegisterAllowlistContains(a OperatorRegisterAvailability, repo string) bool {
	for _, entry := range a.Allowlist {
		if entry.Repo == repo {
			return true
		}
	}
	return false
}

func operatorRegisterAvailabilityValid(a OperatorRegisterAvailability) bool {
	return OperatorID(a.ExpectedRevision) && a.Availability.Valid() && operatorRegisterAllowlistValid(a.Allowlist)
}

func operatorRegisterSelectionValid(s OperatorRegisterSelection) bool {
	return OperatorRegisterRepoValid(s.Repo) && OperatorRegisterTagValid(s.Tag) &&
		OperatorRegisterCommitValid(s.ExpectedCommit) && OperatorRegisterSHA256Valid(s.ExpectedManifestSha256) &&
		OperatorServiceID(s.TargetServiceID)
}

func operatorRegisterPreviewValid(p OperatorRegisterPreview) bool {
	if !OperatorID(p.PlanID) || !OperatorID(p.ExpectedRevision) || !operatorRegisterSelectionValid(p.Selection) ||
		!OperatorTime(p.ExpiresAt) {
		return false
	}
	c := p.Confirmation
	return c.Required && c.ID != nil && OperatorID(*c.ID) && c.PhraseKey != nil &&
		operatorPhrase("service_install", *c.PhraseKey)
}

// OperatorRegisterConfirmationValid checks the exact server-issued phrase.
func OperatorRegisterConfirmationValid(preview OperatorRegisterPreview, response string) bool {
	return operatorRegisterPreviewValid(preview) && preview.Confirmation.PhraseKey != nil &&
		response == *preview.Confirmation.PhraseKey && operatorDisplay(response, 128)
}

// OperatorRegisterAvailability reads the registration preflight and allowlist.
func (c *Client) OperatorRegisterAvailability(ctx context.Context) (OperatorRegisterAvailability, error) {
	availability, err := operatorRequest(ctx, c, "GET", "/register/availability", nil, func(a OperatorRegisterAvailability) bool {
		return operatorRegisterAvailabilityValid(a)
	}, 200)
	if err != nil {
		var public *OperatorPublicError
		if errors.As(err, &public) && public.Code == "not_found" {
			return OperatorRegisterAvailability{}, &OperatorPublicError{Code: "unsupported_capability"}
		}
		var transport *OperatorError
		if errors.As(err, &transport) && (transport.Status == 404 || transport.Status == 405) {
			return OperatorRegisterAvailability{}, &OperatorPublicError{Code: "unsupported_capability"}
		}
	}
	return availability, err
}

// OperatorRegisterPreview binds the selected release into an expiring plan. It
// never executes and cannot be given a different selection at execute time.
func (c *Client) OperatorRegisterPreview(ctx context.Context, request OperatorRegisterPreviewRequest) (OperatorRegisterPreview, error) {
	if !OperatorID(request.ExpectedRevision) || !OperatorRegisterRepoValid(request.Repo) ||
		!OperatorRegisterTagValid(request.Tag) || !OperatorRegisterCommitValid(request.ExpectedCommit) ||
		!OperatorRegisterSHA256Valid(request.ExpectedManifestSha256) {
		return OperatorRegisterPreview{}, &OperatorPublicError{Code: "invalid_request"}
	}
	body := struct {
		ExpectedRevision       string `json:"expectedRevision"`
		Repo                   string `json:"repo"`
		Tag                    string `json:"tag"`
		ExpectedCommit         string `json:"expectedCommit"`
		ExpectedManifestSha256 string `json:"expectedManifestSha256"`
	}{request.ExpectedRevision, request.Repo, request.Tag, request.ExpectedCommit, request.ExpectedManifestSha256}
	return operatorRequest(ctx, c, "POST", "/register/preview", body, func(p OperatorRegisterPreview) bool {
		return operatorRegisterPreviewValid(p) && p.ExpectedRevision == request.ExpectedRevision &&
			p.Selection.Repo == request.Repo && p.Selection.Tag == request.Tag &&
			p.Selection.ExpectedCommit == request.ExpectedCommit &&
			p.Selection.ExpectedManifestSha256 == request.ExpectedManifestSha256
	}, 200)
}

// OperatorRegisterExecute submits exactly one confirmed registration. Core owns
// the durable operation and idempotent replay by key.
func (c *Client) OperatorRegisterExecute(ctx context.Context, request OperatorExecuteRequest, preview OperatorRegisterPreview) (OperatorSubmission, error) {
	if !operatorRegisterPreviewValid(preview) || request.PlanID != preview.PlanID ||
		request.ExpectedRevision != preview.ExpectedRevision || !operatorIdempotency.MatchString(request.IdempotencyKey) ||
		request.ConfirmationID == nil || preview.Confirmation.ID == nil || *request.ConfirmationID != *preview.Confirmation.ID ||
		request.ConfirmationResponse == nil || !OperatorRegisterConfirmationValid(preview, *request.ConfirmationResponse) {
		return OperatorSubmission{}, &OperatorPublicError{Code: "confirmation_required"}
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
	return operatorRequest(ctx, c, "POST", "/register/execute", body, func(s OperatorSubmission) bool {
		return s.Kind == "accepted" && s.Result == nil && s.Operation.Valid() && s.Operation.Scope == "" &&
			s.Operation.ActionID == "service_registration" &&
			s.Operation.ServiceID == preview.Selection.TargetServiceID &&
			slices.Contains(s.Operation.Targets, preview.Selection.TargetServiceID)
	}, 200, 202)
}
