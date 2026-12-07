package api

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"io"
	"net/http"
	"strconv"
	"strings"
	"time"
)

const (
	terminalViewerHeader     = "x-service-lasso-terminal-viewer"
	terminalControllerHeader = "x-service-lasso-terminal-controller"
	terminalResponseBytes    = 96 * 1024
	terminalOutputBytes      = 64 * 1024
	terminalInputBytes       = 48000
	terminalMaxSequence      = 9007199254740991
)

type TerminalSize struct {
	Rows int `json:"rows"`
	Cols int `json:"cols"`
}

func (size TerminalSize) valid() bool {
	return size.Rows >= 1 && size.Rows <= 1000 && size.Cols >= 1 && size.Cols <= 1000
}

type TerminalMetadata struct {
	ServiceID    string               `json:"serviceId"`
	SessionID    *string              `json:"sessionId"`
	Generation   string               `json:"generation"`
	Availability OperatorAvailability `json:"availability"`
	Rows         int                  `json:"rows"`
	Cols         int                  `json:"cols"`
	Sequence     int64                `json:"sequence"`
	Closed       bool                 `json:"closed"`
	ReadOnly     bool                 `json:"readOnly"`
	InputAllowed bool                 `json:"inputAllowed"`
}

type terminalAttach struct {
	ServiceID  string `json:"serviceId"`
	SessionID  string `json:"sessionId"`
	Generation string `json:"generation"`
	LeaseToken string `json:"leaseToken"`
	ReadOnly   bool   `json:"readOnly"`
	ExpiresAt  string `json:"expiresAt"`
	Rows       int    `json:"rows"`
	Cols       int    `json:"cols"`
}

// TerminalViewer is private to the attachment owner. Its methods are serial;
// the owner must never send the viewer through a Bubble Tea command result.
type TerminalViewer struct {
	client       *Client
	path         string
	serviceID    string
	sessionID    string
	generation   string
	token        string
	expires      time.Time
	controller   string
	controlUntil time.Time
	preview      terminalPreview
}

func terminalError(code string) error {
	return &OperatorPublicError{Code: code}
}

func terminalResponseError() error {
	return &OperatorError{Stage: "response"}
}

type terminalErrorEnvelope struct {
	ContractVersion string            `json:"contractVersion"`
	RequestID       string            `json:"requestId"`
	GeneratedAt     string            `json:"generatedAt"`
	Error           operatorErrorBody `json:"error"`
}

type terminalHeaders struct {
	viewer     string
	controller string
}

// The usual operator request lifecycle holds original requests and responses
// through program join. Terminal data belongs to the short-lived viewer only,
// so this path shares the trusted connection and codec without observation.
func terminalRequest[T any](ctx context.Context, client *Client, method, path string, body any, headers terminalHeaders) (T, error) {
	var zero T
	// Read the already admitted endpoint rather than accepting a second URL.
	parsed, err := parseBaseURL(client.baseURL)
	if err != nil || !isLoopbackHost(parsed.Hostname()) {
		return zero, terminalError("permission_denied")
	}
	ctx, cancel := context.WithTimeout(ctx, requestTimeout)
	defer cancel()

	var source io.Reader
	if body != nil {
		raw, err := json.Marshal(body)
		if err != nil || len(raw) > OperatorRequestBytes {
			return zero, terminalError("invalid_request")
		}
		defer clear(raw)
		source = bytes.NewReader(raw)
	}
	req, err := http.NewRequestWithContext(ctx, method, client.baseURL+"/api/operator/v2"+path, source)
	if err != nil {
		return zero, &OperatorError{Stage: "configuration"}
	}
	if source != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	if client.operatorToken != "" {
		if client.authMode == AuthModeLocalAdmin {
			req.Header.Set("x-service-lasso-admin-token", client.operatorToken)
		} else {
			req.Header.Set("Authorization", "Bearer "+client.operatorToken)
		}
	}
	if headers.viewer != "" {
		req.Header.Set(terminalViewerHeader, headers.viewer)
	}
	if headers.controller != "" {
		req.Header.Set(terminalControllerHeader, headers.controller)
	}

	response, err := client.http.Do(req)
	if err != nil {
		// Transport and codec causes can contain raw input and must not escape.
		return zero, &OperatorError{Stage: "transport"}
	}
	limit := terminalResponseBytes
	if response.StatusCode != http.StatusOK {
		limit = OperatorErrorBytes
	}
	raw, readErr := io.ReadAll(io.LimitReader(response.Body, int64(limit+1)))
	closeErr := response.Body.Close()
	defer clear(raw)
	if readErr != nil || closeErr != nil || len(raw) > limit {
		return zero, terminalResponseError()
	}
	if response.StatusCode != http.StatusOK {
		var envelope terminalErrorEnvelope
		if decodeOperator(raw, &envelope, limit) == nil &&
			envelope.ContractVersion == OperatorContract && OperatorID(envelope.RequestID) &&
			OperatorTime(envelope.GeneratedAt) && operatorEnum(envelope.Error.Code, operatorErrorCodes...) &&
			operatorErrorPolicyValid(envelope.Error, response.StatusCode) && len(envelope.Error.FieldErrors) == 0 {
			return zero, terminalError(envelope.Error.Code)
		}
		return zero, safeHTTPError(method, "/api/operator/v2", response.StatusCode)
	}
	var envelope OperatorEnvelope[T]
	if decodeOperator(raw, &envelope, limit) != nil || envelope.ContractVersion != OperatorContract ||
		!OperatorID(envelope.RequestID) || !OperatorTime(envelope.GeneratedAt) {
		return zero, terminalResponseError()
	}
	return envelope.Data, nil
}

func terminalPath(serviceID string) (string, error) {
	path, err := operatorServicePath(serviceID)
	if err != nil {
		return "", err
	}
	return path + "/terminal", nil
}

func terminalOpaque(value string, size int) bool {
	if len(value) != base64.RawURLEncoding.EncodedLen(size) {
		return false
	}
	decoded, err := base64.RawURLEncoding.Strict().DecodeString(value)
	defer clear(decoded)
	return err == nil && len(decoded) == size
}

func terminalDeadline(value string, maximum time.Duration, prior time.Time) (time.Time, bool) {
	deadline, err := time.Parse(operatorUTC, value)
	now := time.Now()
	return deadline, err == nil && OperatorTime(value) && deadline.After(now) &&
		!deadline.After(now.Add(maximum)) && (prior.IsZero() || !deadline.After(prior))
}

func (c *Client) OperatorTerminalMetadata(ctx context.Context, serviceID string) (TerminalMetadata, error) {
	path, err := terminalPath(serviceID)
	if err != nil {
		return TerminalMetadata{}, err
	}
	value, err := terminalRequest[TerminalMetadata](ctx, c, http.MethodGet, path, nil, terminalHeaders{})
	if err != nil {
		return TerminalMetadata{}, err
	}
	size := TerminalSize{Rows: value.Rows, Cols: value.Cols}
	if value.ServiceID != serviceID || !OperatorID(value.Generation) || !value.Availability.Valid() ||
		!size.valid() || !value.ReadOnly || value.Sequence < 0 ||
		(value.SessionID != nil && !terminalOpaque(*value.SessionID, 24)) ||
		(value.Availability.Available && (value.SessionID == nil || value.Closed)) ||
		(value.InputAllowed && !value.Availability.Available) {
		return TerminalMetadata{}, terminalResponseError()
	}
	return value, nil
}

func (c *Client) OperatorTerminalAttach(ctx context.Context, metadata TerminalMetadata) (*TerminalViewer, TerminalSize, error) {
	path, err := terminalPath(metadata.ServiceID)
	if err != nil {
		return nil, TerminalSize{}, err
	}
	if metadata.SessionID == nil || !metadata.Availability.Available || metadata.Closed {
		return nil, TerminalSize{}, terminalError("dependency_blocked")
	}
	value, err := terminalRequest[terminalAttach](ctx, c, http.MethodPost, path+"/attach", struct{}{}, terminalHeaders{})
	if err != nil {
		return nil, TerminalSize{}, err
	}
	size := TerminalSize{Rows: value.Rows, Cols: value.Cols}
	expires, valid := terminalDeadline(value.ExpiresAt, 15*time.Minute, time.Time{})
	if !valid || !value.ReadOnly || !size.valid() || !terminalOpaque(value.LeaseToken, 32) ||
		!terminalOpaque(value.SessionID, 24) || !OperatorID(value.Generation) || value.ServiceID != metadata.ServiceID {
		return nil, TerminalSize{}, terminalResponseError()
	}
	viewer := &TerminalViewer{client: c, path: path, serviceID: value.ServiceID, sessionID: value.SessionID,
		generation: value.Generation, token: value.LeaseToken, expires: expires}
	if !viewer.matches(metadata.ServiceID, *metadata.SessionID, metadata.Generation) {
		_ = viewer.Detach(ctx)
		return nil, TerminalSize{}, terminalError("binding_stale")
	}
	return viewer, size, nil
}

func (v *TerminalViewer) matches(service, session, generation string) bool {
	return service == v.serviceID && session == v.sessionID && generation == v.generation
}

func (v *TerminalViewer) readHeaders() terminalHeaders {
	return terminalHeaders{viewer: v.token}
}

func (v *TerminalViewer) controlHeaders() terminalHeaders {
	return terminalHeaders{viewer: v.token, controller: v.controller}
}

func (v *TerminalViewer) active() bool {
	return v.token != "" && time.Now().Before(v.expires)
}

func (v *TerminalViewer) InputEnabled() bool {
	return v.active() && v.controller != "" && time.Now().Before(v.controlUntil)
}

type terminalFrame struct {
	Sequence        int64    `json:"sequence"`
	DataBase64Parts []string `json:"dataBase64Parts"`
}

type terminalOutput struct {
	ServiceID      string          `json:"serviceId"`
	SessionID      string          `json:"sessionId"`
	Generation     string          `json:"generation"`
	Frames         []terminalFrame `json:"frames"`
	Sequence       int64           `json:"sequence"`
	LatestSequence int64           `json:"latestSequence"`
	RetainedStart  int64           `json:"retainedStart"`
	Gap            bool            `json:"gap"`
	Closed         bool            `json:"closed"`
	Rows           int             `json:"rows"`
	Cols           int             `json:"cols"`
}

// TerminalOutput contains only page progress and geometry. Frames are consumed
// synchronously by the caller, after the whole page passes admission.
type TerminalOutput struct {
	Size           TerminalSize
	Sequence       int64
	LatestSequence int64
	Closed         bool
}

func (v *TerminalViewer) ReadOutput(ctx context.Context, after int64, consume func(gap bool, data []byte)) (TerminalOutput, error) {
	if !v.active() {
		return TerminalOutput{}, terminalError("binding_stale")
	}
	if after < 0 || after > terminalMaxSequence {
		return TerminalOutput{}, terminalError("invalid_request")
	}
	path := v.path + "/output?after=" + strconv.FormatInt(after, 10)
	value, err := terminalRequest[terminalOutput](ctx, v.client, http.MethodGet, path, nil, v.readHeaders())
	if err != nil {
		return TerminalOutput{}, err
	}
	frames, valid := value.decode(v, after)
	for _, frame := range frames {
		defer clear(frame)
	}
	if !valid {
		return TerminalOutput{}, terminalResponseError()
	}
	if value.Gap {
		consume(true, nil)
	}
	for _, frame := range frames {
		consume(false, frame)
	}
	if value.Closed {
		v.clearControl()
	}
	return TerminalOutput{Size: TerminalSize{Rows: value.Rows, Cols: value.Cols}, Sequence: value.Sequence,
		LatestSequence: value.LatestSequence, Closed: value.Closed}, nil
}

func (page terminalOutput) decode(v *TerminalViewer, after int64) ([][]byte, bool) {
	size := TerminalSize{Rows: page.Rows, Cols: page.Cols}
	if !v.matches(page.ServiceID, page.SessionID, page.Generation) || !size.valid() || len(page.Frames) > 16 ||
		page.LatestSequence < after || page.RetainedStart < 1 || page.RetainedStart-1 > page.LatestSequence ||
		page.Gap != (after < page.RetainedStart-1) || page.Sequence < after || page.Sequence > page.LatestSequence {
		return nil, false
	}
	expected := max(after, page.RetainedStart-1)
	total := 0
	frames := make([][]byte, 0, len(page.Frames))
	for _, frame := range page.Frames {
		expected++
		if frame.Sequence != expected {
			return frames, false
		}
		data, ok := decodeTerminalFrame(frame.DataBase64Parts, terminalOutputBytes-total)
		frames = append(frames, data)
		if !ok {
			return frames, false
		}
		total += len(data)
	}
	return frames, expected == page.Sequence && (len(frames) != 0 || page.Sequence == page.LatestSequence)
}

func decodeTerminalFrame(parts []string, remaining int) ([]byte, bool) {
	if len(parts) < 1 || len(parts) > 22 {
		return nil, false
	}
	var data []byte
	for index, part := range parts {
		if len(part) == 0 || len(part) > 4096 || len(part)%4 != 0 || strings.ContainsAny(part, "\r\n") ||
			(index < len(parts)-1 && (len(part) != 4096 || strings.Contains(part, "="))) {
			return data, false
		}
		raw, err := base64.StdEncoding.Strict().DecodeString(part)
		if err != nil || len(raw) > remaining-len(data) {
			clear(raw)
			return data, false
		}
		data = append(data, raw...)
		clear(raw)
	}
	return data, len(data) > 0
}

type terminalPreview struct {
	ServiceID    string               `json:"serviceId"`
	SessionID    string               `json:"sessionId"`
	Generation   string               `json:"generation"`
	ActionID     string               `json:"actionId"`
	PlanID       string               `json:"planId"`
	Effects      []string             `json:"effects"`
	ExpiresAt    string               `json:"expiresAt"`
	Confirmation terminalConfirmation `json:"confirmation"`
}

type terminalConfirmation struct {
	Required  bool   `json:"required"`
	ID        string `json:"id"`
	PhraseKey string `json:"phraseKey"`
	ExpiresAt string `json:"expiresAt"`
}

func (v *TerminalViewer) PreviewInput(ctx context.Context) (time.Time, error) {
	v.preview = terminalPreview{}
	if !v.active() || v.InputEnabled() {
		return time.Time{}, terminalError("binding_stale")
	}
	value, err := terminalRequest[terminalPreview](ctx, v.client, http.MethodPost,
		v.path+"/input/preview", struct{}{}, v.readHeaders())
	if err != nil {
		return time.Time{}, err
	}
	confirmation := value.Confirmation
	expires, valid := terminalDeadline(value.ExpiresAt, time.Minute, v.expires)
	if !valid || !v.matches(value.ServiceID, value.SessionID, value.Generation) ||
		value.ActionID != "terminal_input_enable" || !confirmation.Required ||
		!terminalScopedID(value.PlanID, "terminal-plan-") || !terminalScopedID(confirmation.ID, "terminal-confirm-") ||
		confirmation.ExpiresAt != value.ExpiresAt || len(value.Effects) != 1 || value.Effects[0] != "enable_terminal_input" ||
		!terminalPhrase(confirmation.PhraseKey) {
		return time.Time{}, terminalResponseError()
	}
	v.preview = value
	return expires, nil
}

func terminalScopedID(value, prefix string) bool {
	suffix, ok := strings.CutPrefix(value, prefix)
	return ok && terminalOpaque(suffix, 32)
}

func terminalPhrase(value string) bool {
	suffix, ok := strings.CutPrefix(value, "ENABLE TERMINAL INPUT ")
	return ok && len(suffix) == 16 && strings.IndexFunc(suffix, func(r rune) bool {
		return !(r >= 'a' && r <= 'f' || r >= '0' && r <= '9')
	}) == -1
}

type terminalEnable struct {
	ServiceID       string `json:"serviceId"`
	SessionID       string `json:"sessionId"`
	Generation      string `json:"generation"`
	ControllerToken string `json:"controllerToken"`
	ReadOnly        bool   `json:"readOnly"`
	ExpiresAt       string `json:"expiresAt"`
}

func (v *TerminalViewer) EnableInput(ctx context.Context) error {
	// A separate explicit user action is required after PreviewInput. Consume
	// the approval locally even if the request times out or is refused.
	preview := v.preview
	v.preview = terminalPreview{}
	if !v.active() || v.InputEnabled() {
		return terminalError("binding_stale")
	}
	if _, ok := terminalDeadline(preview.ExpiresAt, time.Minute, v.expires); !ok {
		return terminalError("confirmation_required")
	}
	body := struct {
		PlanID               string `json:"planId"`
		ConfirmationID       string `json:"confirmationId"`
		ConfirmationResponse string `json:"confirmationResponse"`
	}{preview.PlanID, preview.Confirmation.ID, preview.Confirmation.PhraseKey}
	value, err := terminalRequest[terminalEnable](ctx, v.client, http.MethodPost, v.path+"/input/enable", body, v.readHeaders())
	if err != nil {
		return err
	}
	expires, valid := terminalDeadline(value.ExpiresAt, 5*time.Minute, v.expires)
	if !valid || !v.matches(value.ServiceID, value.SessionID, value.Generation) || value.ReadOnly ||
		!terminalOpaque(value.ControllerToken, 32) || value.ControllerToken == v.token {
		return terminalResponseError()
	}
	v.controller = value.ControllerToken
	v.controlUntil = expires
	return nil
}

type terminalInputResult struct {
	ServiceID  string `json:"serviceId"`
	Accepted   bool   `json:"accepted"`
	ByteLength int    `json:"byteLength"`
}

func (v *TerminalViewer) Input(ctx context.Context, data []byte) error {
	if !v.InputEnabled() {
		return terminalError("permission_denied")
	}
	if len(data) < 1 || len(data) > terminalInputBytes {
		return terminalError("invalid_request")
	}
	body := struct {
		DataBase64 string `json:"dataBase64"`
	}{base64.StdEncoding.EncodeToString(data)}
	value, err := terminalRequest[terminalInputResult](ctx, v.client, http.MethodPost, v.path+"/input", body, v.controlHeaders())
	if err != nil {
		return err
	}
	if value.ServiceID != v.serviceID || !value.Accepted || value.ByteLength != len(data) {
		return terminalResponseError()
	}
	return nil
}

type terminalResizeResult struct {
	ServiceID string `json:"serviceId"`
	Resized   bool   `json:"resized"`
	Rows      int    `json:"rows"`
	Cols      int    `json:"cols"`
}

func (v *TerminalViewer) Resize(ctx context.Context, size TerminalSize) error {
	if !v.InputEnabled() {
		return terminalError("permission_denied")
	}
	if !size.valid() {
		return terminalError("invalid_request")
	}
	value, err := terminalRequest[terminalResizeResult](ctx, v.client, http.MethodPost, v.path+"/resize", size, v.controlHeaders())
	if err != nil {
		return err
	}
	if value.ServiceID != v.serviceID || !value.Resized || value.Rows != size.Rows || value.Cols != size.Cols {
		return terminalResponseError()
	}
	return nil
}

func (v *TerminalViewer) clearControl() {
	v.preview = terminalPreview{}
	v.controller = ""
	v.controlUntil = time.Time{}
}

func (v *TerminalViewer) DisableInput(ctx context.Context) error {
	v.clearControl()
	if !v.active() {
		return nil
	}
	value, err := terminalRequest[struct {
		ServiceID string `json:"serviceId"`
		ReadOnly  bool   `json:"readOnly"`
	}](ctx, v.client, http.MethodPost, v.path+"/input/disable", struct{}{}, v.readHeaders())
	if err == nil && (value.ServiceID != v.serviceID || !value.ReadOnly) {
		return terminalResponseError()
	}
	return err
}

func (v *TerminalViewer) Detach(ctx context.Context) error {
	v.clearControl()
	headers := v.readHeaders()
	v.token = ""
	if headers.viewer == "" {
		return nil
	}
	value, err := terminalRequest[struct {
		ServiceID string `json:"serviceId"`
		Detached  bool   `json:"detached"`
	}](ctx, v.client, http.MethodPost, v.path+"/detach", struct{}{}, headers)
	if err == nil && (value.ServiceID != v.serviceID || !value.Detached) {
		return terminalResponseError()
	}
	return err
}
