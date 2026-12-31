package api

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
	"unicode"
)

const trustResponseBytes = 8 << 20

// TrustCertificate is one certificate or publisher trust record reported by Core.
type TrustCertificate struct {
	ID             string
	Name           string
	PublisherID    string
	Kind           string
	Fingerprint    string
	ValidFrom      string
	ExpiresAt      string
	Status         string
	Scope          []string
	ApprovalMethod string
}

// ShortFingerprint returns the leading hex characters of the full SHA-256.
func (c TrustCertificate) ShortFingerprint() string {
	fingerprint := strings.Map(func(r rune) rune {
		if r == ':' || unicode.IsSpace(r) {
			return -1
		}
		return r
	}, c.Fingerprint)
	if len(fingerprint) <= 12 {
		return fingerprint
	}
	return fingerprint[:12]
}

type TrustCertificatesResult struct {
	Available    bool
	Certificates []TrustCertificate
}

type ServiceTrustStatus struct {
	ServiceID              string
	ApprovalStatus         string
	PublisherID            string
	PublisherName          string
	Fingerprint            string
	CertExpiresAt          string
	AllowInsecureExecution bool
	AllowInsecureUpdates   bool
	Reason                 string
}

type TrustServicesResult struct {
	Available bool
	Services  map[string]ServiceTrustStatus
}

type ApproveTrustServiceRequest struct {
	PublisherID string `json:"publisherId"`
	Fingerprint string `json:"fingerprint,omitempty"`
}

type CertificateExpiry struct {
	Status        string
	DaysRemaining int
	Label         string
}

// EvaluateCertificateExpiry classifies an expiry timestamp without treating an
// unparseable timestamp as valid.
func EvaluateCertificateExpiry(expiresAt string, now time.Time) CertificateExpiry {
	expires, ok := parseTrustTime(expiresAt)
	if !ok {
		return CertificateExpiry{Status: "unknown", Label: "Unknown"}
	}
	if !expires.After(now) {
		days := int(now.Sub(expires) / (24 * time.Hour))
		label := "Expired (0d)"
		if days > 0 {
			label = fmt.Sprintf("Expired (-%dd)", days)
		}
		return CertificateExpiry{Status: "expired", DaysRemaining: -days, Label: label}
	}
	remaining := expires.Sub(now)
	days := int(remaining / (24 * time.Hour))
	if days <= 30 {
		return CertificateExpiry{Status: "expiring_soon", DaysRemaining: days, Label: fmt.Sprintf("Expiring (%dd)", days)}
	}
	return CertificateExpiry{Status: "valid", DaysRemaining: days, Label: fmt.Sprintf("Valid (%dd)", days)}
}

// EffectiveTrustStatus never promotes an expired or unknown certificate to Active.
func EffectiveTrustStatus(cert TrustCertificate, now time.Time) string {
	raw := strings.ToLower(strings.TrimSpace(cert.Status))
	switch raw {
	case "revoked":
		return "Revoked"
	case "disabled":
		return "Disabled"
	case "expired":
		return "Expired"
	}
	expiry := EvaluateCertificateExpiry(cert.ExpiresAt, now)
	if expiry.Status == "expired" {
		return "Expired"
	}
	if raw == "active" && expiry.Status != "unknown" {
		return "Active"
	}
	return "Unknown"
}

func parseTrustTime(raw string) (time.Time, bool) {
	value := strings.TrimSpace(raw)
	if value == "" {
		return time.Time{}, false
	}
	for _, layout := range []string{
		time.RFC3339Nano,
		time.RFC3339,
		"2006-01-02T15:04:05.999999999",
		"2006-01-02T15:04:05",
		"2006-01-02 15:04:05",
		"2006-01-02",
	} {
		if parsed, err := time.Parse(layout, value); err == nil {
			return parsed, true
		}
	}
	return time.Time{}, false
}

func normalizeTrustKind(raw string) string {
	value := strings.TrimSpace(raw)
	normalized := strings.ToLower(value)
	normalized = strings.ReplaceAll(normalized, "-", "_")
	normalized = strings.ReplaceAll(normalized, " ", "_")
	switch normalized {
	case "publisher":
		return "Publisher"
	case "tls_ca", "ca", "root_ca":
		return "TLS CA"
	case "tls_leaf", "leaf":
		return "TLS Leaf"
	}
	return value
}

func normalizeApprovalStatus(raw string) string {
	value := strings.ToLower(strings.TrimSpace(raw))
	value = strings.ReplaceAll(value, "-", "_")
	value = strings.ReplaceAll(value, " ", "_")
	switch value {
	case "ok", "approve":
		return "approved"
	case "pending", "pending_approval", "awaiting", "awaitingapproval":
		return "awaiting_approval"
	case "insecure", "override", "insecureoverride":
		return "insecure_override"
	}
	return value
}

func decodeTrustRows(raw []byte, keys ...string) ([]map[string]json.RawMessage, error) {
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 {
		return nil, fmt.Errorf("empty trust response")
	}
	if trimmed[0] == '[' {
		var rows []map[string]json.RawMessage
		if err := json.Unmarshal(trimmed, &rows); err != nil {
			return nil, err
		}
		return rows, nil
	}
	var wrapper map[string]json.RawMessage
	if err := json.Unmarshal(trimmed, &wrapper); err != nil {
		return nil, err
	}
	for _, key := range keys {
		value, ok := wrapper[key]
		if !ok {
			continue
		}
		if bytes.Equal(bytes.TrimSpace(value), []byte("null")) {
			return nil, nil
		}
		var rows []map[string]json.RawMessage
		if err := json.Unmarshal(value, &rows); err != nil {
			return nil, err
		}
		return rows, nil
	}
	return nil, fmt.Errorf("trust response missing rows")
}

func trustRawField(row map[string]json.RawMessage, keys ...string) json.RawMessage {
	for _, key := range keys {
		if value, ok := row[key]; ok {
			return value
		}
	}
	return nil
}

func trustStringField(row map[string]json.RawMessage, keys ...string) string {
	for _, key := range keys {
		raw, ok := row[key]
		if !ok || len(raw) == 0 || bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
			continue
		}
		var value string
		if err := json.Unmarshal(raw, &value); err == nil && value != "" {
			return value
		}
	}
	return ""
}

func trustBoolField(row map[string]json.RawMessage, keys ...string) bool {
	raw := trustRawField(row, keys...)
	if len(raw) == 0 {
		return false
	}
	var value bool
	if err := json.Unmarshal(raw, &value); err == nil {
		return value
	}
	return false
}

func trustStringSliceField(row map[string]json.RawMessage, keys ...string) []string {
	for _, key := range keys {
		raw, ok := row[key]
		if !ok || len(raw) == 0 || bytes.Equal(bytes.TrimSpace(raw), []byte("null")) {
			continue
		}
		var single string
		if err := json.Unmarshal(raw, &single); err == nil {
			if single == "" {
				continue
			}
			return []string{single}
		}
		var list []string
		if err := json.Unmarshal(raw, &list); err == nil {
			if len(list) == 0 {
				continue
			}
			return list
		}
		var untyped []any
		if err := json.Unmarshal(raw, &untyped); err == nil {
			out := make([]string, 0, len(untyped))
			for _, item := range untyped {
				if text, ok := item.(string); ok && text != "" {
					out = append(out, text)
				}
			}
			if len(out) > 0 {
				return out
			}
		}
	}
	return nil
}

func parseTrustCertificate(row map[string]json.RawMessage) TrustCertificate {
	cert := TrustCertificate{
		ID:             trustStringField(row, "id", "certId", "keyId"),
		Name:           trustStringField(row, "name", "displayName", "publisherName", "publisherId", "subject"),
		PublisherID:    trustStringField(row, "publisherId", "publisher_id"),
		Kind:           normalizeTrustKind(trustStringField(row, "kind", "type")),
		Fingerprint:    trustStringField(row, "fingerprint", "sha256", "fingerprintSha256", "fingerprint_sha256"),
		ValidFrom:      trustStringField(row, "validFrom", "valid_from", "notBefore", "not_before"),
		ExpiresAt:      trustStringField(row, "expiresAt", "expires_at", "notAfter", "not_after", "expiry"),
		Status:         strings.ToLower(strings.TrimSpace(trustStringField(row, "status", "trustStatus", "trust_status"))),
		Scope:          trustStringSliceField(row, "scope", "scopes", "repos", "services", "sans"),
		ApprovalMethod: trustStringField(row, "approvalMethod", "approval_method", "approvedBy"),
	}
	if cert.Name == "" {
		cert.Name = cert.PublisherID
	}
	if cert.Name == "" {
		cert.Name = cert.ID
	}
	if cert.ID == "" {
		cert.ID = cert.Name
	}
	return cert
}

func parseServiceTrustStatus(row map[string]json.RawMessage) ServiceTrustStatus {
	return ServiceTrustStatus{
		ServiceID:              trustStringField(row, "serviceId", "service_id", "id"),
		ApprovalStatus:         normalizeApprovalStatus(trustStringField(row, "approvalStatus", "approval_status", "approval", "status")),
		PublisherID:            trustStringField(row, "publisherId", "publisher_id"),
		PublisherName:          trustStringField(row, "publisherName", "publisher_name", "displayName"),
		Fingerprint:            trustStringField(row, "fingerprint", "sha256", "fingerprintSha256"),
		CertExpiresAt:          trustStringField(row, "certExpiresAt", "cert_expires_at", "expiresAt", "expires_at", "notAfter", "not_after", "expiry"),
		AllowInsecureExecution: trustBoolField(row, "allowInsecureExecution", "allow_insecure_execution"),
		AllowInsecureUpdates:   trustBoolField(row, "allowInsecureUpdates", "allow_insecure_updates"),
		Reason:                 trustStringField(row, "reason", "message"),
	}
}

func (c *Client) trustRequest(ctx context.Context, method, path string, body []byte) (int, []byte, error) {
	if c == nil || c.http == nil {
		return 0, nil, &OperatorError{Stage: "configuration"}
	}
	requestCtx, cancel := context.WithTimeout(ctx, requestTimeout)
	defer cancel()
	var source io.Reader
	if body != nil {
		source = bytes.NewReader(body)
	}
	req, err := http.NewRequestWithContext(requestCtx, method, c.baseURL+path, source)
	if err != nil {
		return 0, nil, &OperatorError{Stage: "configuration", cause: err}
	}
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	if c.operatorToken != "" {
		if c.authMode == AuthModeOAuthBearer {
			req.Header.Set("Authorization", "Bearer "+c.operatorToken)
		} else {
			req.Header.Set("x-service-lasso-admin-token", c.operatorToken)
		}
	}
	response, err := c.http.Do(req)
	if err != nil {
		return 0, nil, operatorTransportFailure("transport", response, err)
	}
	defer response.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(response.Body, trustResponseBytes+1))
	if err != nil {
		return response.StatusCode, nil, &OperatorError{Stage: "response", cause: err}
	}
	if len(raw) > trustResponseBytes {
		return response.StatusCode, nil, &OperatorError{Stage: "response"}
	}
	return response.StatusCode, raw, nil
}

// GetTrustCertificates reads certificate rows with a legacy fallback path.
func (c *Client) GetTrustCertificates(ctx context.Context) (TrustCertificatesResult, error) {
	path := "/api/v1/trust/certificates"
	status, raw, err := c.trustRequest(ctx, "GET", path, nil)
	if err != nil {
		return TrustCertificatesResult{}, err
	}
	if status == http.StatusNotFound || status == http.StatusMethodNotAllowed {
		path = "/api/v1/certificates"
		status, raw, err = c.trustRequest(ctx, "GET", path, nil)
		if err != nil {
			return TrustCertificatesResult{}, err
		}
		if status == http.StatusNotFound || status == http.StatusMethodNotAllowed {
			return TrustCertificatesResult{Available: false, Certificates: nil}, nil
		}
	}
	if status < 200 || status >= 300 {
		return TrustCertificatesResult{}, safeHTTPError("GET", path, status)
	}
	rows, err := decodeTrustRows(raw, "certificates", "items", "rows")
	if err != nil {
		return TrustCertificatesResult{}, &OperatorError{Stage: "response", cause: err}
	}
	certificates := make([]TrustCertificate, 0, len(rows))
	for _, row := range rows {
		certificates = append(certificates, parseTrustCertificate(row))
	}
	return TrustCertificatesResult{Available: true, Certificates: certificates}, nil
}

// GetTrustServices reads per-service trust approval state.
func (c *Client) GetTrustServices(ctx context.Context) (TrustServicesResult, error) {
	path := "/api/v1/trust/services"
	status, raw, err := c.trustRequest(ctx, "GET", path, nil)
	if err != nil {
		return TrustServicesResult{}, err
	}
	if status == http.StatusNotFound || status == http.StatusMethodNotAllowed {
		return TrustServicesResult{Available: false, Services: map[string]ServiceTrustStatus{}}, nil
	}
	if status < 200 || status >= 300 {
		return TrustServicesResult{}, safeHTTPError("GET", path, status)
	}
	rows, err := decodeTrustRows(raw, "services", "items", "rows")
	if err != nil {
		return TrustServicesResult{}, &OperatorError{Stage: "response", cause: err}
	}
	services := make(map[string]ServiceTrustStatus, len(rows))
	for _, row := range rows {
		entry := parseServiceTrustStatus(row)
		if entry.ServiceID == "" {
			continue
		}
		services[entry.ServiceID] = entry
	}
	return TrustServicesResult{Available: true, Services: services}, nil
}

func trustExplicitApproved(row map[string]json.RawMessage) bool {
	for _, key := range []string{"ok", "approved"} {
		raw := trustRawField(row, key)
		if len(raw) == 0 {
			continue
		}
		var boolean bool
		if json.Unmarshal(raw, &boolean) == nil && boolean {
			return true
		}
		var text string
		if json.Unmarshal(raw, &text) == nil {
			switch strings.ToLower(strings.TrimSpace(text)) {
			case "ok", "approved":
				return true
			}
		}
	}
	return false
}

// ApproveTrustService posts an explicit publisher approval for one service.
func (c *Client) ApproveTrustService(ctx context.Context, serviceID string, req ApproveTrustServiceRequest) (ServiceTrustStatus, error) {
	if strings.TrimSpace(serviceID) == "" {
		return ServiceTrustStatus{}, &OperatorPublicError{Code: "invalid_request"}
	}
	path := "/api/v1/trust/services/" + url.PathEscape(serviceID) + "/approve"
	payload := map[string]any{"publisherId": req.PublisherID}
	if req.Fingerprint != "" {
		payload["fingerprint"] = req.Fingerprint
	}
	body, err := json.Marshal(payload)
	if err != nil {
		return ServiceTrustStatus{}, &OperatorError{Stage: "invalid_request", cause: err}
	}
	status, raw, err := c.trustRequest(ctx, "POST", path, body)
	if err != nil {
		return ServiceTrustStatus{}, err
	}
	if status < 200 || status >= 300 {
		return ServiceTrustStatus{}, safeHTTPError("POST", path, status)
	}
	trimmed := bytes.TrimSpace(raw)
	if len(trimmed) == 0 {
		return ServiceTrustStatus{}, &OperatorError{Stage: "response"}
	}
	var object map[string]json.RawMessage
	if err := json.Unmarshal(trimmed, &object); err != nil || object == nil {
		return ServiceTrustStatus{}, &OperatorError{Stage: "response"}
	}
	target := object
	for _, key := range []string{"service", "data"} {
		if nestedRaw, ok := object[key]; ok {
			var nested map[string]json.RawMessage
			if err := json.Unmarshal(nestedRaw, &nested); err == nil && nested != nil {
				target = nested
				break
			}
		}
	}
	parsed := parseServiceTrustStatus(target)
	if parsed.ServiceID == "" {
		parsed.ServiceID = serviceID
	}
	if trustExplicitApproved(target) || trustExplicitApproved(object) || strings.EqualFold(strings.TrimSpace(trustStringField(target, "status")), "ok") {
		parsed.ApprovalStatus = "approved"
	}
	if parsed.ApprovalStatus == "approved" && parsed.ServiceID != serviceID && parsed.ServiceID != "" {
		if trustStringField(target, "serviceId", "service_id") == "" {
			parsed.ServiceID = serviceID
		}
	}
	return parsed, nil
}
