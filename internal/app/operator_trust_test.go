package app

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func trustFixedClock() time.Time {
	return time.Date(2026, 6, 1, 12, 0, 0, 0, time.UTC)
}

func trustFixtureCertificates(now time.Time) []api.TrustCertificate {
	return []api.TrustCertificate{
		{
			ID:             "pub-1",
			Name:           "Example Publisher",
			PublisherID:    "pub-1",
			Kind:           "Publisher",
			Fingerprint:    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
			ValidFrom:      "2025-01-01T00:00:00Z",
			ExpiresAt:      now.Add(82 * 24 * time.Hour).Format(time.RFC3339),
			Status:         "active",
			Scope:          []string{"repo-a", "repo-b"},
			ApprovalMethod: "operator-confirmation",
		},
		{
			ID:             "ca-1",
			Name:           "Example Root CA",
			Kind:           "TLS CA",
			Fingerprint:    "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
			ValidFrom:      "2024-01-01T00:00:00Z",
			ExpiresAt:      now.Add(12 * 24 * time.Hour).Format(time.RFC3339),
			Status:         "active",
			Scope:          []string{"service/demo"},
			ApprovalMethod: "bootstrap",
		},
		{
			ID:             "leaf-1",
			Name:           "Example TLS Leaf",
			Kind:           "TLS Leaf",
			Fingerprint:    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
			ValidFrom:      "2025-06-01T00:00:00Z",
			ExpiresAt:      now.Add(-3 * 24 * time.Hour).Format(time.RFC3339),
			Status:         "active",
			Scope:          []string{"localhost"},
			ApprovalMethod: "manual",
		},
	}
}

func TestSecurityViewRendersTrustCertificatesAndInspector(t *testing.T) {
	now := trustFixedClock()
	m := sharedScreenFixture("security", "success", 120, 40)
	m.trustClock = func() time.Time { return now }
	m.trustCertificates = trustFixtureCertificates(now)
	m.trustCertificatesAvailable = true
	m.trustCertificateIndex = 0
	view := ansi.Strip(m.View())
	for _, want := range []string{
		"Trust & Certificates", "NAME / PUBLISHER", "KIND", "FINGERPRINT", "EXPIRY", "STATUS",
		"Example Publisher", "Publisher", "Example Root CA", "TLS CA", "Example TLS Leaf", "TLS Leaf",
		"0123456789ab", "fedcba987654", "aaaaaaaaaaaa",
		"Valid (82d)", "Expiring (12d)", "Expired (-3d)",
		"Active", "Expired",
		"Certificate inspector", "Certificate: Example Publisher",
		"Full fingerprint: 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
		"Scope: repo-a, repo-b", "Valid from: 2025-01-01T00:00:00Z",
		"Expiry: " + now.Add(82*24*time.Hour).Format(time.RFC3339) + " · Valid (82d)",
		"Days remaining: 82", "Approval method: operator-confirmation",
	} {
		if !strings.Contains(view, want) {
			t.Fatalf("security trust view missing %q\n%s", want, view)
		}
	}
}

func TestSecurityTrustCertificateNavigationAndViewsFocusIsolation(t *testing.T) {
	now := trustFixedClock()
	build := func() operatorModel {
		m := sharedScreenFixture("security", "success", 120, 40)
		m.trustClock = func() time.Time { return now }
		m.trustCertificates = trustFixtureCertificates(now)
		m.trustCertificatesAvailable = true
		m.trustCertificateIndex = 0
		return m
	}
	m := build()
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyDown})
	m = next.(operatorModel)
	if m.trustCertificateIndex != 1 {
		t.Fatalf("certificate index did not move down: %d", m.trustCertificateIndex)
	}
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "Certificate: Example Root CA") || !strings.Contains(view, "Full fingerprint: fedcba9876543210") {
		t.Fatalf("inspector did not follow selected certificate\n%s", view)
	}
	next, _ = m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("k")})
	m = next.(operatorModel)
	if m.trustCertificateIndex != 0 {
		t.Fatalf("certificate index did not move up: %d", m.trustCertificateIndex)
	}

	views := build()
	views.railFocused = true
	beforeCursor := views.l1RailCursor
	next, _ = views.Update(tea.KeyMsg{Type: tea.KeyDown})
	views = next.(operatorModel)
	if views.trustCertificateIndex != 0 || !views.railFocused {
		t.Fatalf("Views focus leaked certificate navigation: index=%d rail=%v", views.trustCertificateIndex, views.railFocused)
	}
	if views.l1RailCursor == beforeCursor {
		t.Fatal("Views focus did not keep tree navigation sticky")
	}
}

func TestSecurityViewNeverTreatsExpiredOrRevokedCertificatesAsActive(t *testing.T) {
	now := trustFixedClock()
	m := sharedScreenFixture("security", "success", 120, 40)
	m.trustClock = func() time.Time { return now }
	m.trustCertificates = []api.TrustCertificate{
		{
			ID: "expired-active", Name: "Expired Publisher", Kind: "Publisher",
			Fingerprint: "11111111111111111111111111111111", Status: "active",
			ExpiresAt: now.Add(-5 * 24 * time.Hour).Format(time.RFC3339),
		},
		{
			ID: "revoked-cert", Name: "Revoked Publisher", Kind: "Publisher",
			Fingerprint: "22222222222222222222222222222222", Status: "revoked",
			ExpiresAt: now.Add(20 * 24 * time.Hour).Format(time.RFC3339),
		},
	}
	m.trustCertificatesAvailable = true
	view := ansi.Strip(m.View())
	if !strings.Contains(view, "Expired") || !strings.Contains(view, "Revoked") {
		t.Fatalf("expired/revoked statuses missing\n%s", view)
	}
	if strings.Contains(view, "Active") {
		t.Fatalf("expired/revoked certificate was silently shown Active\n%s", view)
	}
	if !strings.Contains(view, "Effective status: Expired") {
		t.Fatalf("inspector did not mark expired certificate\n%s", view)
	}
}

func TestOverviewAndDetailRenderServiceApprovalBadgesAndExpirySummary(t *testing.T) {
	now := trustFixedClock()
	m := sharedScreenFixture("overview", "success", 120, 40)
	m.trustClock = func() time.Time { return now }
	m.services.Rows = append(m.services.Rows, operatorJourneyService("svc-insecure"), operatorJourneyService("svc-revoked"))
	m.acceptPageSelection(m.ticket())
	fingerprint := "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
	m.serviceTrust = map[string]api.ServiceTrustStatus{
		"demo-api": {
			ServiceID: "demo-api", ApprovalStatus: "awaiting_approval",
			PublisherID: "pub-1", PublisherName: "Example Publisher",
			Fingerprint: fingerprint, CertExpiresAt: now.Add(82 * 24 * time.Hour).Format(time.RFC3339),
		},
		"demo-web":     {ServiceID: "demo-web", ApprovalStatus: "approved", CertExpiresAt: now.Add(40 * 24 * time.Hour).Format(time.RFC3339)},
		"svc-insecure": {ServiceID: "svc-insecure", ApprovalStatus: "insecure_override"},
		"svc-revoked":  {ServiceID: "svc-revoked", ApprovalStatus: "revoked"},
	}
	m.row = 0
	view := ansi.Strip(m.View())
	for _, want := range []string{"Awaiting Approval", "Approved", "Insecure", "Revoked", "Inspector · demo-api", "Certificate", "Valid (82d)", "Publisher", "Example Publisher", "0123456789ab"} {
		if !strings.Contains(view, want) {
			t.Fatalf("overview trust approval view missing %q\n%s", want, view)
		}
	}

	statuses := []struct {
		status      string
		label       string
		expiryLabel string
		duration    time.Duration
	}{
		{"awaiting_approval", "Awaiting Approval", "Valid (82d)", 82 * 24 * time.Hour},
		{"approved", "Approved", "Expiring (12d)", 12 * 24 * time.Hour},
		{"insecure_override", "Insecure", "Expired (-3d)", -3 * 24 * time.Hour},
		{"revoked", "Revoked", "Valid (82d)", 82 * 24 * time.Hour},
		{"expired", "Expired", "Expired (-3d)", -3 * 24 * time.Hour},
	}
	for _, tc := range statuses {
		t.Run(tc.status, func(t *testing.T) {
			detail := serviceDetailsModel(120, 40)
			detail.trustClock = func() time.Time { return now }
			detail.serviceTrust = map[string]api.ServiceTrustStatus{
				"@nginx": {
					ServiceID: "@nginx", ApprovalStatus: tc.status,
					PublisherID: "pub-1", PublisherName: "Example Publisher",
					Fingerprint: fingerprint, CertExpiresAt: now.Add(tc.duration).Format(time.RFC3339),
				},
			}
			text := ansi.Strip(detail.View())
			for _, want := range []string{tc.label, "Certificate: " + tc.expiryLabel, "Publisher: Example Publisher (pub-1)", "Fingerprint: " + fingerprint} {
				if !strings.Contains(text, want) {
					t.Fatalf("service detail for %s missing %q\n%s", tc.status, want, text)
				}
			}
		})
	}
}

func TestApproveShortcutModalAndConfirmUpdatesServiceStatus(t *testing.T) {
	now := trustFixedClock()
	fingerprint := "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
	expiry := now.Add(82 * 24 * time.Hour).Format(time.RFC3339)
	var postedPath string
	var postedBody map[string]any
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		postedPath = r.Method + " " + r.URL.Path
		if r.URL.Path != "/api/v1/trust/services/demo-api/approve" {
			t.Errorf("unexpected approve path %s", r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
			return
		}
		if r.Header.Get("x-service-lasso-admin-token") != "trust-token" {
			t.Error("approve request missing auth")
		}
		raw, _ := io.ReadAll(r.Body)
		postedBody = map[string]any{}
		if err := json.Unmarshal(raw, &postedBody); err != nil {
			t.Errorf("invalid approve body: %v", err)
		}
		_ = json.NewEncoder(w).Encode(map[string]any{
			"serviceId": "demo-api", "approvalStatus": "approved",
			"publisherId": "pub-1", "publisherName": "Acme Publisher",
			"fingerprint": fingerprint, "expiresAt": expiry,
		})
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "trust-token")
	if err != nil {
		t.Fatal(err)
	}
	m := sharedScreenFixture("overview", "success", 120, 40)
	m.ctx = context.Background()
	m.client = client
	m.trustClock = func() time.Time { return now }
	m.serviceTrust = map[string]api.ServiceTrustStatus{
		"demo-api": {
			ServiceID: "demo-api", ApprovalStatus: "awaiting_approval",
			PublisherID: "pub-1", PublisherName: "Acme Publisher",
			Fingerprint: fingerprint, CertExpiresAt: expiry, AllowInsecureExecution: true, Reason: "stale",
		},
	}
	m.row = 0
	if !m.approveShortcutAvailable() {
		t.Fatal("approve shortcut not available for awaiting-approval selection")
	}
	next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("A")})
	m = next.(operatorModel)
	if cmd != nil || m.approvalModal == nil || m.approvalModal.ServiceID != "demo-api" {
		t.Fatalf("approve shortcut did not open confirmation modal: %+v", m.approvalModal)
	}
	view := ansi.Strip(m.View())
	for _, want := range []string{
		"Approve Service Publisher", "Service: demo-api", "Acme Publisher", "pub-1",
		"Certificate fingerprint: " + fingerprint, "Fingerprint (short): " + fingerprint[:12],
		"Certificate expiry: " + expiry + " · Valid (82d)",
		"Confirm (Enter / y)", "Cancel (Esc / n)",
	} {
		if !strings.Contains(view, want) {
			t.Fatalf("approval modal missing %q\n%s", want, view)
		}
	}
	next, cmd = m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if cmd == nil {
		t.Fatal("confirm did not dispatch approval request")
	}
	msg := cmd()
	next, _ = m.Update(msg)
	m = next.(operatorModel)
	if postedPath != "POST /api/v1/trust/services/demo-api/approve" {
		t.Fatalf("wrong approve request %q", postedPath)
	}
	if postedBody["approvalMethod"] != "operator" || postedBody["publisherId"] != "pub-1" || postedBody["fingerprint"] != fingerprint {
		t.Fatalf("wrong approve request body %v", postedBody)
	}
	if m.approvalModal != nil {
		t.Fatal("successful approval did not close modal")
	}
	if m.serviceTrust["demo-api"].ApprovalStatus != "approved" {
		t.Fatalf("service status not updated to approved: %+v", m.serviceTrust["demo-api"])
	}
	if got := m.serviceTrust["demo-api"]; got.AllowInsecureExecution || got.Reason != "" {
		t.Fatalf("stale trust fields retained: %+v", got)
	}
	if m.approvalNotice == "" {
		t.Fatal("successful approval did not show confirmation notice")
	}
	after := ansi.Strip(m.View())
	if !strings.Contains(after, "Approved") || !strings.Contains(after, "Approval: ") {
		t.Fatalf("approved notice or badge missing\n%s", after)
	}
}

func TestApproveShortcutBlockedWithViewsFocusAndForNonAwaitingServices(t *testing.T) {
	now := trustFixedClock()
	m := sharedScreenFixture("overview", "success", 120, 40)
	m.trustClock = func() time.Time { return now }
	m.serviceTrust = map[string]api.ServiceTrustStatus{
		"demo-api": {ServiceID: "demo-api", ApprovalStatus: "awaiting_approval", PublisherID: "pub-1", Fingerprint: "abcd"},
	}
	m.row = 0
	m.railFocused = true
	next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("A")})
	m = next.(operatorModel)
	if m.approvalModal != nil || !m.railFocused || m.serviceTrust["demo-api"].ApprovalStatus != "awaiting_approval" {
		t.Fatal("approve shortcut fired while Views had focus")
	}
	if m.bindingAllowed("A") {
		t.Fatal("approve shortcut was advertised while Views had focus")
	}

	for _, status := range []string{"approved", "insecure_override", "revoked", "expired", ""} {
		other := sharedScreenFixture("overview", "success", 120, 40)
		other.trustClock = func() time.Time { return now }
		other.serviceTrust = map[string]api.ServiceTrustStatus{
			"demo-api": {ServiceID: "demo-api", ApprovalStatus: status, PublisherID: "pub-1"},
		}
		other.row = 0
		next, _ := other.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("A")})
		other = next.(operatorModel)
		if other.approvalModal != nil {
			t.Fatalf("approve shortcut opened modal for %q service", status)
		}
	}

	detail := serviceDetailsModel(120, 40)
	detail.trustClock = func() time.Time { return now }
	detail.serviceTrust = map[string]api.ServiceTrustStatus{
		"@nginx": {ServiceID: "@nginx", ApprovalStatus: "awaiting_approval", PublisherID: "pub-1", Fingerprint: "abcd"},
	}
	next, _ = detail.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("A")})
	detail = next.(operatorModel)
	if detail.approvalModal == nil || detail.approvalModal.ServiceID != "@nginx" {
		t.Fatal("service detail main panel did not open approval modal")
	}
	detailView := ansi.Strip(detail.View())
	for _, want := range []string{"Approve Service Publisher", "Service: @nginx", "Views", "Confirm (Enter / y)", "Cancel (Esc / n)"} {
		if !strings.Contains(detailView, want) {
			t.Fatalf("service detail approval modal missing %q\n%s", want, detailView)
		}
	}
}

func TestApproveFailureSurfacesErrorWithoutMutatingStatus(t *testing.T) {
	now := trustFixedClock()
	fingerprint := "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
	cases := []struct {
		name   string
		status int
		body   string
	}{
		{"http error", http.StatusInternalServerError, `{"error":"failed"}`},
		{"malformed json", http.StatusOK, `{not-json`},
		{"missing confirmation", http.StatusOK, `{}`},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(tc.body))
			}))
			defer server.Close()
			client, err := api.NewClient(server.URL, server.Client(), "trust-token")
			if err != nil {
				t.Fatal(err)
			}
			m := sharedScreenFixture("overview", "success", 120, 40)
			m.ctx = context.Background()
			m.client = client
			m.trustClock = func() time.Time { return now }
			m.serviceTrust = map[string]api.ServiceTrustStatus{
				"demo-api": {
					ServiceID: "demo-api", ApprovalStatus: "awaiting_approval",
					PublisherID: "pub-1", PublisherName: "Acme Publisher", Fingerprint: fingerprint,
					CertExpiresAt: now.Add(82 * 24 * time.Hour).Format(time.RFC3339),
				},
			}
			m.row = 0
			next, _ := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("A")})
			m = next.(operatorModel)
			next, cmd := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
			m = next.(operatorModel)
			if cmd == nil {
				t.Fatal("missing approve dispatch")
			}
			next, _ = m.Update(cmd())
			m = next.(operatorModel)
			if m.approvalModal == nil || m.approvalModal.Error == "" {
				t.Fatalf("failed approval did not retain modal error: %+v", m.approvalModal)
			}
			if m.serviceTrust["demo-api"].ApprovalStatus != "awaiting_approval" {
				t.Fatalf("failed approval mutated service status: %+v", m.serviceTrust["demo-api"])
			}
			view := ansi.Strip(m.View())
			if !strings.Contains(view, "Approval failed") {
				t.Fatalf("failed approval notice missing\n%s", view)
			}
			next, _ = m.Update(tea.KeyMsg{Type: tea.KeyEsc})
			m = next.(operatorModel)
			if m.approvalModal != nil {
				t.Fatal("Esc did not close failed approval modal")
			}
			if after := ansi.Strip(m.View()); !strings.Contains(after, "Awaiting Approval") {
				t.Fatalf("failed approval changed displayed status\n%s", after)
			}
		})
	}
}

func TestSecurityLoadFetchesTrustCertificates(t *testing.T) {
	now := trustFixedClock()
	binding := selectedOperatorTestContext("a")
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/operator/v2/security":
			row := `{"kind":"current_actor","rowId":"current-actor","actorKind":"local-token","permissions":["workspace:read"]}`
			_ = json.NewEncoder(w).Encode(map[string]any{
				"contractVersion": api.OperatorContract, "requestId": "request", "generatedAt": "2026-10-08T00:00:00.000Z",
				"data": map[string]any{
					"snapshotId": "security-snapshot", "sourceRevision": "security-revision",
					"expiresAt": "2099-10-08T00:00:00.000Z", "nextCursor": nil, "truncated": false,
					"rows": []json.RawMessage{json.RawMessage(row)},
				},
			})
		case "/api/v1/trust/certificates":
			_ = json.NewEncoder(w).Encode(map[string]any{"certificates": []any{
				map[string]any{
					"id": "pub-1", "name": "Example Publisher", "kind": "publisher",
					"fingerprint": "0123456789abcdef0123456789abcdef", "status": "active",
					"expiresAt": now.Add(82 * 24 * time.Hour).Format(time.RFC3339),
				},
			}})
		default:
			t.Errorf("unexpected security trust request %s", r.URL.Path)
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "trust-token")
	if err != nil {
		t.Fatal(err)
	}
	m := operatorModel{
		ctx: context.Background(), client: client, epoch: 1, journey: "security", focus: 1,
		binding: binding, discovery: &api.OperatorDiscovery{}, width: 120, height: 40,
	}
	m.trustClock = func() time.Time { return now }
	loaded := m.load(nil)().(operatorLoaded)
	if loaded.Err != nil {
		t.Fatal(loaded.Err)
	}
	next, _ := m.Update(loaded)
	m = next.(operatorModel)
	if !m.trustCertificatesAvailable || len(m.trustCertificates) != 1 || m.trustCertificates[0].Name != "Example Publisher" {
		t.Fatalf("security load did not publish trust certificates: %+v", m.trustCertificates)
	}
	if view := ansi.Strip(m.View()); !strings.Contains(view, "Trust & Certificates") || !strings.Contains(view, "Example Publisher") || !strings.Contains(view, "Valid (82d)") {
		t.Fatalf("loaded trust certificates not rendered\n%s", view)
	}
}

func runTrustLoadedCommand(t *testing.T, cmd tea.Cmd) operatorTrustLoaded {
	t.Helper()
	if cmd == nil {
		t.Fatal("missing trust follow-up command")
	}
	var found *operatorTrustLoaded
	var walk func(tea.Msg)
	walk = func(msg tea.Msg) {
		switch value := msg.(type) {
		case tea.BatchMsg:
			for _, child := range value {
				if child != nil {
					walk(child())
				}
			}
		case operatorTrustLoaded:
			copy := value
			found = &copy
		}
	}
	walk(cmd())
	if found == nil {
		t.Fatal("trust follow-up result missing")
	}
	return *found
}

func TestOverviewLoadFetchesTrustServicesThroughFollowUp(t *testing.T) {
	now := trustFixedClock()
	binding := selectedOperatorTestContext("a")
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/operator/v2/services":
			_ = json.NewEncoder(w).Encode(map[string]any{
				"contractVersion": api.OperatorContract, "requestId": "request", "generatedAt": "2026-10-08T00:00:00.000Z",
				"data": map[string]any{
					"snapshotId": "snapshot", "sourceRevision": "revision", "expiresAt": "2099-10-08T00:00:00.000Z",
					"nextCursor": nil, "truncated": false,
					"rows": []api.OperatorService{{
						ServiceID: "demo-api", DisplayName: "Demo API", DefinitionRevision: "definition", Generation: "generation",
						ModelEpoch: "epoch", Installed: "yes", Configured: "yes", Running: "yes", HealthStatus: "unknown", UpdateStatus: "not_checked",
						CapabilityIDs: []string{},
					}},
				},
			})
		case "/api/v1/trust/services":
			_ = json.NewEncoder(w).Encode(map[string]any{"services": []any{
				map[string]any{
					"serviceId": "demo-api", "approvalStatus": "awaiting_approval",
					"publisherId": "pub-1", "publisherName": "Example Publisher",
					"fingerprint": "0123456789abcdef", "expiresAt": now.Add(82 * 24 * time.Hour).Format(time.RFC3339),
				},
			}})
		default:
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()
	client, err := api.NewClient(server.URL, server.Client(), "trust-token")
	if err != nil {
		t.Fatal(err)
	}
	discovery := &api.OperatorDiscovery{Capabilities: []api.OperatorCapability{{
		ID: "read_overview", Availability: api.OperatorAvailability{Supported: true, Available: true},
		RequiredProfile: "observer", RequiredScopes: []string{"service-lasso:read"}, ConfirmationPolicy: "none", BindingRequirements: []string{},
	}}}
	m := operatorModel{
		ctx: context.Background(), client: client, epoch: 1, journey: "overview", focus: 1,
		binding: binding, discovery: discovery, width: 120, height: 40,
	}
	m.trustClock = func() time.Time { return now }
	loaded := m.load(nil)().(operatorLoaded)
	if loaded.Err != nil {
		t.Fatal(loaded.Err)
	}
	next, cmd := m.Update(loaded)
	m = next.(operatorModel)
	trustMsg := runTrustLoadedCommand(t, cmd)
	next, _ = m.Update(trustMsg)
	m = next.(operatorModel)
	status, ok := m.serviceTrustStatus("demo-api")
	if !ok || status.ApprovalStatus != "awaiting_approval" || status.PublisherName != "Example Publisher" {
		t.Fatalf("overview trust follow-up did not publish service trust: %+v", m.serviceTrust)
	}
	if view := ansi.Strip(m.View()); !strings.Contains(view, "Awaiting Approval") || !strings.Contains(view, "Certificate") || !strings.Contains(view, "Valid (82d)") {
		t.Fatalf("follow-up trust status not rendered\n%s", view)
	}
}
