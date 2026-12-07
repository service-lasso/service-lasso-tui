package api

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"reflect"
	"strings"
	"testing"
	"time"
)

const securityPolicyFixture = `{"kind":"policy","rowId":"runtime-policy","remoteAuthRequired":true,"trustProxyHeaders":false,"ssoEnabled":true,"localTokenConfigured":true,"localOperatorConfigured":false,"forceSso":false,"firstRunPending":false,"credentialsAcknowledged":true}`
const securityActorFixture = `{"kind":"current_actor","rowId":"current-actor","actorKind":"local-root","permissions":["workspace:read","security:manage"]}`
const securityGroupFixture = `{"kind":"group","rowId":"group-owner","groupId":"owner","label":"Owner","permissions":["*"],"requiredForRecovery":true}`
const securityPermissionFixture = `{"kind":"permission","rowId":"permission-workspace:read","permissionId":"workspace:read","label":"Workspace visibility","markers":["read-only"]}`
const securityProviderFixture = `{"kind":"provider","rowId":"provider-zitadel","providerKind":"zitadel"}`

func TestOperatorSecurityDecodesClosedRowKinds(t *testing.T) {
	cases := []struct {
		raw  string
		want OperatorSecurityRow
	}{
		{securityPolicyFixture, OperatorSecurityRow{RowID: "runtime-policy", Policy: &OperatorSecurityPolicy{
			Kind: "policy", RowID: "runtime-policy", RemoteAuthRequired: true, SSOEnabled: true, LocalTokenConfigured: true, CredentialsAcknowledged: true}}},
		{securityActorFixture, OperatorSecurityRow{RowID: "current-actor", Actor: &OperatorSecurityActor{
			Kind: "current_actor", RowID: "current-actor", ActorKind: "local-root", Permissions: []string{"workspace:read", "security:manage"}}}},
		{securityGroupFixture, OperatorSecurityRow{RowID: "group-owner", Group: &OperatorSecurityGroup{
			Kind: "group", RowID: "group-owner", GroupID: "owner", Label: "Owner", Permissions: []string{"*"}, RequiredForRecovery: true}}},
		{securityPermissionFixture, OperatorSecurityRow{RowID: "permission-workspace:read", Permission: &OperatorSecurityPermission{
			Kind: "permission", RowID: "permission-workspace:read", PermissionID: "workspace:read", Label: "Workspace visibility", Markers: []string{"read-only"}}}},
		{securityProviderFixture, OperatorSecurityRow{RowID: "provider-zitadel", Provider: &OperatorSecurityProvider{
			Kind: "provider", RowID: "provider-zitadel", ProviderKind: "zitadel"}}},
	}
	for _, tc := range cases {
		t.Run(tc.want.RowID, func(t *testing.T) {
			if got, ok := operatorSecurityRow(json.RawMessage(tc.raw)); !ok || !reflect.DeepEqual(got, tc.want) {
				t.Fatalf("closed row did not decode: %+v", got)
			}
		})
	}
}

func TestOperatorSecurityRejectsPrivateAndMalformedFields(t *testing.T) {
	cases := map[string]string{
		"missing boolean":     strings.Replace(securityPolicyFixture, `"trustProxyHeaders":false,`, "", 1),
		"null boolean":        strings.Replace(securityPolicyFixture, `"trustProxyHeaders":false`, `"trustProxyHeaders":null`, 1),
		"wrong row id":        strings.Replace(securityActorFixture, "current-actor", "raw-identity", 1),
		"unknown actor":       strings.Replace(securityActorFixture, "local-root", "unknown-actor", 1),
		"case alias":          strings.Replace(securityActorFixture, "actorKind", "ActorKind", 1),
		"duplicate actor key": strings.Replace(securityActorFixture, `"actorKind":`, `"actorKind":"local-token","actorKind":`, 1),
		"bad grants":          strings.Replace(securityActorFixture, `["workspace:read","security:manage"]`, `["*"]`, 1),
		"duplicate grants":    strings.Replace(securityActorFixture, "security:manage", "workspace:read", 1),
		"raw grant":           strings.Replace(securityActorFixture, "security:manage", "secret/sentinel", 1),
		"raw label":           strings.Replace(securityGroupFixture, `"Owner"`, `"Owner\u001b[1m"`, 1),
		"private token":       strings.TrimSuffix(securityPolicyFixture, "}") + `,"token":"private-sentinel"}`,
		"private claims":      strings.TrimSuffix(securityActorFixture, "}") + `,"claims":{"subject":"sentinel"}}`,
		"private route":       strings.TrimSuffix(securityProviderFixture, "}") + `,"issuerUrl":"https://private.invalid"}`,
		"private marker":      strings.Replace(securityPermissionFixture, "read-only", "raw-scope", 1),
		"duplicate marker":    strings.Replace(securityPermissionFixture, `"read-only"`, `"read-only","read-only"`, 1),
		"unknown row":         strings.Replace(securityProviderFixture, `"kind":"provider"`, `"kind":"unknown"`, 1),
	}
	for name, raw := range cases {
		t.Run(name, func(t *testing.T) {
			if _, ok := operatorSecurityRow(json.RawMessage(raw)); ok {
				t.Fatal("invalid security row was accepted")
			}
		})
	}
}

func TestOperatorSecurityReadsBoundedPages(t *testing.T) {
	now := time.Now().UTC()
	calls := make(chan string, 3)
	handler := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		calls <- r.Method + " " + r.URL.RequestURI()
		rows := []json.RawMessage{json.RawMessage(securityPolicyFixture)}
		var next *string
		switch r.URL.Query().Get("cursor") {
		case "":
			cursor := "bound continuation"
			next = &cursor
		case "bound continuation":
			rows = []json.RawMessage{json.RawMessage(securityGroupFixture)}
		case "invalid":
			rows = []json.RawMessage{json.RawMessage(securityGroupFixture), json.RawMessage(`{"kind":"group","private":"sentinel"}`)}
		}
		data := OperatorPage[json.RawMessage]{SnapshotID: "security-snapshot", SourceRevision: "safe-revision",
			Rows: rows, NextCursor: next, ExpiresAt: now.Add(time.Minute).Format(operatorUTC)}
		_ = json.NewEncoder(w).Encode(OperatorEnvelope[OperatorPage[json.RawMessage]]{
			ContractVersion: OperatorContract, RequestID: "security-request", GeneratedAt: now.Format(operatorUTC), Data: data})
	}))
	defer handler.Close()
	client := &Client{baseURL: handler.URL, http: handler.Client()}
	first, err := client.OperatorSecurity(context.Background(), nil)
	if err != nil || len(first.Rows) != 1 || first.Rows[0].Policy == nil || first.NextCursor == nil {
		t.Fatalf("initial security page failed: %v", err)
	}
	second, err := client.OperatorSecurity(context.Background(), first.NextCursor)
	if err != nil || len(second.Rows) != 1 || second.Rows[0].Group == nil || second.NextCursor != nil || second.SnapshotID != first.SnapshotID {
		t.Fatalf("continued security page failed: %v", err)
	}
	bad := "invalid"
	partial, err := client.OperatorSecurity(context.Background(), &bad)
	var responseErr *OperatorError
	if !errors.As(err, &responseErr) || responseErr.Stage != "response" || partial.Rows != nil || strings.Contains(err.Error(), "sentinel") {
		t.Fatal("malformed page exposed partial rows or raw data")
	}
	for _, want := range []string{"GET /api/operator/v2/security?limit=25", "GET /api/operator/v2/security?cursor=bound+continuation&limit=25", "GET /api/operator/v2/security?cursor=invalid&limit=25"} {
		if got := <-calls; got != want {
			t.Fatalf("security request = %s, want %s", got, want)
		}
	}
}

func TestOperatorSecurityRecognizesCanonicalCoreErrors(t *testing.T) {
	cases := []struct {
		name   string
		field  string
		status int
		code   string
		retry  string
		typed  bool
	}{
		{"authorization", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 403, "permission_denied", "never", true},
		{"authentication", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 401, "authentication_required", "never", true},
		{"stale cursor", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 409, "binding_stale", "new_preview", true},
		{"unavailable source", `,"generatedAt":"2026-12-07T00:00:00.000Z"`, 503, "source_unavailable", "read_retry", true},
		{"legacy without timestamp", "", 503, "source_unavailable", "read_retry", true},
		{"invalid timestamp", `,"generatedAt":"private-sentinel"`, 503, "source_unavailable", "read_retry", false},
		{"null timestamp", `,"generatedAt":null`, 503, "source_unavailable", "read_retry", false},
		{"extra field", `,"generatedAt":"2026-12-07T00:00:00.000Z","private":"private-sentinel"`, 503, "source_unavailable", "read_retry", false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				w.WriteHeader(tc.status)
				_, _ = w.Write([]byte(`{"contractVersion":"service-lasso-operator.v2","requestId":"request"` + tc.field +
					`,"error":{"code":"` + tc.code + `","messageKey":"operator.error.` + tc.code +
					`","retryability":"` + tc.retry + `","fieldErrors":[]}}`))
			}))
			defer server.Close()
			client := &Client{baseURL: server.URL, http: server.Client()}
			_, err := client.OperatorSecurity(context.Background(), nil)
			var public *OperatorPublicError
			if errors.As(err, &public) != tc.typed || tc.typed && public.Code != tc.code {
				t.Fatalf("Core error classification did not match: %v", err)
			}
			if err == nil || strings.Contains(err.Error(), "private-sentinel") {
				t.Fatal("private error data was exposed")
			}
		})
	}
}
