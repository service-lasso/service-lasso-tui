package api

import (
	"context"
	"net/url"
	"regexp"
	"slices"
	"unicode"
	"unicode/utf8"
)

// OperatorConfigRevision is one bounded configuration backup row. It never
// carries the backup file content.
type OperatorConfigRevision struct {
	RevisionID       string  `json:"revisionId"`
	CreatedAt        string  `json:"createdAt"`
	Actor            string  `json:"actor"`
	Reason           *string `json:"reason"`
	PreviousHash     string  `json:"previousHash"`
	CurrentHash      string  `json:"currentHash"`
	ValidationStatus string  `json:"validationStatus"`
}

// OperatorConfigBackupsPage is the closed continuation handle for the backup
// projection. Cursor ownership is checked by revision-shaped validation only.
type OperatorConfigBackupsPage struct {
	NextCursor *string `json:"nextCursor"`
}

// OperatorConfigBackups is the paged backup list and the current content hash.
type OperatorConfigBackups struct {
	ServiceID   string                    `json:"serviceId"`
	Revisions   []OperatorConfigRevision  `json:"revisions"`
	Page        OperatorConfigBackupsPage `json:"page"`
	CurrentHash string                    `json:"currentHash"`
}

// OperatorConfigDiffLine is one redacted, bounded context/added/removed line.
type OperatorConfigDiffLine struct {
	Kind string `json:"kind"`
	Text string `json:"text"`
}

// OperatorConfigDiff is the bounded diff between one backup and the current
// configuration document.
type OperatorConfigDiff struct {
	ServiceID   string                   `json:"serviceId"`
	RevisionID  string                   `json:"revisionId"`
	BackupHash  string                   `json:"backupHash"`
	CurrentHash string                   `json:"currentHash"`
	Lines       []OperatorConfigDiffLine `json:"lines"`
	Truncated   bool                     `json:"truncated"`
}

// OperatorConfigDriftSummary is the closed drift count projection.
type OperatorConfigDriftSummary struct {
	Total     int `json:"total"`
	Drifted   int `json:"drifted"`
	Unchanged int `json:"unchanged"`
	Changed   int `json:"changed"`
	Missing   int `json:"missing"`
	Unmanaged int `json:"unmanaged"`
}

// OperatorConfigDriftFile is one bounded drift observation without an absolute
// host path.
type OperatorConfigDriftFile struct {
	Path           string  `json:"path"`
	Status         string  `json:"status"`
	DesiredHash    *string `json:"desiredHash"`
	CurrentHash    *string `json:"currentHash"`
	DesiredSize    *int    `json:"desiredSize"`
	CurrentSize    *int    `json:"currentSize"`
	DesiredPreview *string `json:"desiredPreview"`
	CurrentPreview *string `json:"currentPreview"`
}

// OperatorConfigDrift is the closed configuration drift projection.
type OperatorConfigDrift struct {
	ServiceID  string                     `json:"serviceId"`
	CheckedAt  string                     `json:"checkedAt"`
	Configured bool                       `json:"configured"`
	Summary    OperatorConfigDriftSummary `json:"summary"`
	Files      []OperatorConfigDriftFile  `json:"files"`
}

// OperatorConfigRestoreConfirmation is the restore-specific confirmation
// projection; Core reports the expiry at the plan level, not here.
type OperatorConfigRestoreConfirmation struct {
	Required  bool    `json:"required"`
	ID        *string `json:"id"`
	PhraseKey *string `json:"phraseKey"`
}

// OperatorConfigRestoreSummary counts the added and removed diff lines.
type OperatorConfigRestoreSummary struct {
	Added   int `json:"added"`
	Removed int `json:"removed"`
}

// OperatorConfigRestorePreview is the bound, expiring restore plan.
type OperatorConfigRestorePreview struct {
	PlanID           string                            `json:"planId"`
	ExpectedRevision string                            `json:"expectedRevision"`
	RevisionID       string                            `json:"revisionId"`
	BackupHash       string                            `json:"backupHash"`
	CurrentHash      string                            `json:"currentHash"`
	DiffSummary      OperatorConfigRestoreSummary      `json:"diffSummary"`
	Confirmation     OperatorConfigRestoreConfirmation `json:"confirmation"`
	ExpiresAt        string                            `json:"expiresAt"`
}

// OperatorConfigRestoreExecuteRequest is the exact five-field execute body.
type OperatorConfigRestoreExecuteRequest struct {
	PlanID               string
	ExpectedRevision     string
	IdempotencyKey       string
	ConfirmationID       string
	ConfirmationResponse string
}

var (
	operatorConfigRevisionID = regexp.MustCompile(`^[A-Za-z0-9._-]{1,128}$`)
	operatorConfigHash       = regexp.MustCompile(`^[a-f0-9]{64}$`)
)

// OperatorConfigRevisionID reports whether value is a bounded backup ID.
func OperatorConfigRevisionID(value string) bool { return operatorConfigRevisionID.MatchString(value) }

// Config history text may contain tab/newline, unlike single-line display text.
func operatorConfigText(value string, max int) bool {
	if !utf8.ValidString(value) || utf8.RuneCountInString(value) > max {
		return false
	}
	for _, r := range value {
		if unicode.IsControl(r) && r != '\t' && r != '\n' && r != '\r' {
			return false
		}
	}
	return true
}

func operatorConfigHashValid(value string) bool { return operatorConfigHash.MatchString(value) }

func operatorConfigRevisionValid(revision OperatorConfigRevision) bool {
	return operatorConfigRevisionID.MatchString(revision.RevisionID) && OperatorTime(revision.CreatedAt) &&
		operatorDisplay(revision.Actor, 128) && (revision.Reason == nil || operatorDisplay(*revision.Reason, 512)) &&
		operatorConfigHashValid(revision.PreviousHash) && operatorConfigHashValid(revision.CurrentHash) &&
		operatorEnum(revision.ValidationStatus, "valid", "invalid")
}

func operatorConfigBackupsValid(backups OperatorConfigBackups, serviceID string, max int) bool {
	if backups.ServiceID != serviceID || backups.Revisions == nil || len(backups.Revisions) > max ||
		!operatorConfigHashValid(backups.CurrentHash) {
		return false
	}
	if backups.Page.NextCursor != nil && !OperatorID(*backups.Page.NextCursor) {
		return false
	}
	seen := map[string]bool{}
	for _, revision := range backups.Revisions {
		if !operatorConfigRevisionValid(revision) || seen[revision.RevisionID] {
			return false
		}
		seen[revision.RevisionID] = true
	}
	return true
}

func operatorConfigDiffValid(diff OperatorConfigDiff, serviceID, revisionID string) bool {
	if diff.ServiceID != serviceID || diff.RevisionID != revisionID ||
		!operatorConfigRevisionID.MatchString(diff.RevisionID) ||
		!operatorConfigHashValid(diff.BackupHash) || !operatorConfigHashValid(diff.CurrentHash) ||
		diff.Lines == nil || len(diff.Lines) > 400 {
		return false
	}
	for _, line := range diff.Lines {
		if !operatorEnum(line.Kind, "context", "added", "removed") || !operatorConfigText(line.Text, 4096) {
			return false
		}
	}
	return true
}

func operatorConfigDriftFileValid(file OperatorConfigDriftFile) bool {
	if !operatorDisplay(file.Path, 512) || file.Path == "" ||
		!operatorEnum(file.Status, "unchanged", "changed", "missing", "unmanaged") {
		return false
	}
	for _, hash := range []*string{file.DesiredHash, file.CurrentHash} {
		if hash != nil && !operatorConfigHashValid(*hash) {
			return false
		}
	}
	for _, size := range []*int{file.DesiredSize, file.CurrentSize} {
		if size != nil && (*size < 0 || *size > 1<<30) {
			return false
		}
	}
	for _, preview := range []*string{file.DesiredPreview, file.CurrentPreview} {
		if preview != nil && !operatorConfigText(*preview, 1024) {
			return false
		}
	}
	return true
}

func operatorConfigDriftValid(drift OperatorConfigDrift, serviceID string) bool {
	summary := drift.Summary
	if drift.ServiceID != serviceID || !OperatorTime(drift.CheckedAt) || drift.Files == nil ||
		len(drift.Files) > 2048 || summary.Total < 0 || summary.Drifted < 0 || summary.Unchanged < 0 ||
		summary.Changed < 0 || summary.Missing < 0 || summary.Unmanaged < 0 ||
		summary.Unchanged+summary.Changed+summary.Missing+summary.Unmanaged != summary.Total ||
		summary.Drifted != summary.Changed+summary.Missing+summary.Unmanaged {
		return false
	}
	for _, file := range drift.Files {
		if !operatorConfigDriftFileValid(file) {
			return false
		}
	}
	return true
}

func operatorConfigRestorePreviewValid(plan OperatorConfigRestorePreview, serviceID, revisionID string) bool {
	if !OperatorID(plan.PlanID) || !OperatorID(plan.ExpectedRevision) ||
		plan.RevisionID != revisionID || !operatorConfigRevisionID.MatchString(plan.RevisionID) ||
		!operatorConfigHashValid(plan.BackupHash) || !operatorConfigHashValid(plan.CurrentHash) ||
		plan.DiffSummary.Added < 0 || plan.DiffSummary.Removed < 0 || !OperatorTime(plan.ExpiresAt) {
		return false
	}
	c := plan.Confirmation
	return c.Required && c.ID != nil && OperatorID(*c.ID) && c.PhraseKey != nil &&
		operatorPhrase("service_configure", *c.PhraseKey)
}

func OperatorConfigRestoreConfirmationValid(plan OperatorConfigRestorePreview, response string) bool {
	return plan.Confirmation.PhraseKey != nil && response == *plan.Confirmation.PhraseKey &&
		operatorDisplay(response, 128) && operatorPhrase("service_configure", response)
}

func operatorConfigBackupsPath(serviceID, tail string) (string, error) {
	path, err := operatorServicePath(serviceID)
	if err != nil {
		return "", err
	}
	return path + "/config" + tail, nil
}

// OperatorConfigBackups reads one bounded page of configuration backups.
func (c *Client) OperatorConfigBackups(ctx context.Context, serviceID string, cursor *string) (OperatorConfigBackups, error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorConfigBackups{}, &OperatorPublicError{Code: "invalid_request"}
	}
	path, err := operatorConfigBackupsPath(serviceID, "/backups"+operatorPaging(cursor, 25, "", ""))
	if err != nil {
		return OperatorConfigBackups{}, err
	}
	return operatorRequest(ctx, c, "GET", path, nil, func(backups OperatorConfigBackups) bool {
		return operatorConfigBackupsValid(backups, serviceID, 25)
	}, 200)
}

// OperatorConfigDiff reads the bounded diff between one backup and the current
// configuration document.
func (c *Client) OperatorConfigDiff(ctx context.Context, serviceID, revisionID string) (OperatorConfigDiff, error) {
	if !operatorConfigRevisionID.MatchString(revisionID) {
		return OperatorConfigDiff{}, &OperatorPublicError{Code: "invalid_request"}
	}
	path, err := operatorConfigBackupsPath(serviceID, "/backups/"+url.PathEscape(revisionID)+"/diff")
	if err != nil {
		return OperatorConfigDiff{}, err
	}
	return operatorRequest(ctx, c, "GET", path, nil, func(diff OperatorConfigDiff) bool {
		return operatorConfigDiffValid(diff, serviceID, revisionID)
	}, 200)
}

// OperatorConfigDrift reads the closed drift projection.
func (c *Client) OperatorConfigDrift(ctx context.Context, serviceID string) (OperatorConfigDrift, error) {
	path, err := operatorConfigBackupsPath(serviceID, "/drift")
	if err != nil {
		return OperatorConfigDrift{}, err
	}
	return operatorRequest(ctx, c, "GET", path, nil, func(drift OperatorConfigDrift) bool {
		return operatorConfigDriftValid(drift, serviceID)
	}, 200)
}

func operatorConfigRestorePath(serviceID, revisionID, mode string) (string, error) {
	if !operatorConfigRevisionID.MatchString(revisionID) {
		return "", &OperatorPublicError{Code: "invalid_request"}
	}
	return operatorConfigBackupsPath(serviceID, "/backups/"+url.PathEscape(revisionID)+"/restore/"+mode)
}

// OperatorConfigRestorePreview binds the selected backup into an expiring
// restore plan. It never executes.
func (c *Client) OperatorConfigRestorePreview(ctx context.Context, serviceID, revisionID, expectedRevision string) (OperatorConfigRestorePreview, error) {
	if !OperatorID(expectedRevision) {
		return OperatorConfigRestorePreview{}, &OperatorPublicError{Code: "invalid_request"}
	}
	path, err := operatorConfigRestorePath(serviceID, revisionID, "preview")
	if err != nil {
		return OperatorConfigRestorePreview{}, err
	}
	body := struct {
		ExpectedRevision string `json:"expectedRevision"`
	}{ExpectedRevision: expectedRevision}
	return operatorRequest(ctx, c, "POST", path, body, func(plan OperatorConfigRestorePreview) bool {
		return operatorConfigRestorePreviewValid(plan, serviceID, revisionID) && plan.ExpectedRevision == expectedRevision
	}, 200)
}

// OperatorConfigRestoreExecute submits exactly one confirmed restore. Core owns
// the durable operation and idempotent replay by key.
func (c *Client) OperatorConfigRestoreExecute(ctx context.Context, serviceID, revisionID string, plan OperatorConfigRestorePreview, request OperatorConfigRestoreExecuteRequest) (OperatorSubmission, error) {
	if !operatorConfigRestorePreviewValid(plan, serviceID, revisionID) ||
		request.PlanID != plan.PlanID || request.ExpectedRevision != plan.ExpectedRevision ||
		!operatorIdempotency.MatchString(request.IdempotencyKey) ||
		plan.Confirmation.ID == nil || request.ConfirmationID != *plan.Confirmation.ID ||
		!OperatorConfigRestoreConfirmationValid(plan, request.ConfirmationResponse) {
		return OperatorSubmission{}, &OperatorPublicError{Code: "invalid_request"}
	}
	path, err := operatorConfigRestorePath(serviceID, revisionID, "execute")
	if err != nil {
		return OperatorSubmission{}, err
	}
	body := struct {
		PlanID               string `json:"planId"`
		ExpectedRevision     string `json:"expectedRevision"`
		IdempotencyKey       string `json:"idempotencyKey"`
		ConfirmationID       string `json:"confirmationId"`
		ConfirmationResponse string `json:"confirmationResponse"`
	}{
		PlanID: request.PlanID, ExpectedRevision: request.ExpectedRevision, IdempotencyKey: request.IdempotencyKey,
		ConfirmationID: request.ConfirmationID, ConfirmationResponse: request.ConfirmationResponse,
	}
	return operatorRequest(ctx, c, "POST", path, body, func(submission OperatorSubmission) bool {
		return submission.Kind == "accepted" && submission.Result == nil && submission.Operation.Valid() &&
			submission.Operation.Scope == "" && submission.Operation.ActionID == "service_configure" &&
			submission.Operation.ServiceID == serviceID && slices.Contains(submission.Operation.Targets, serviceID)
	}, 200, 202)
}
