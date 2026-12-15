package api

import (
	"context"
	"encoding/json"
	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestOnboardingPublicOnlyClosedPolicy(t *testing.T) {
	for _, tc := range []struct {
		name, auth, setup string
		bad               bool
	}{
		{"blank", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":true}`, false},
		{"pending", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":true}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":false}`, false},
		{"established", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false,"credentialsAcknowledged":true,"localTokenConfigured":true}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":true}`, false},
		{"configured-pending", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":true,"credentialsAcknowledged":true,"localTokenConfigured":true}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":true}`, false},
		{"missing", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":false}`, true},
		{"private", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false,"token":"sentinel-private"}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":false}`, true},
		{"vault-path", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":false,"vault":{"path":"private"}}`, true},
		{"wrong-type", `{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":"false"}}}`, `{"contractVersion":"service-lasso.setup-status.v1","setupMode":false}`, true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			calls := 0
			s := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				calls++
				if r.Method != "GET" || r.Header.Get("Authorization") != "" || r.Header.Get("x-service-lasso-admin-token") != "" {
					t.Error("credential or mutation")
				}
				switch r.URL.Path {
				case "/api/runtime/security":
					w.Write([]byte(tc.auth))
				case "/api/setup/status":
					var authEnvelope map[string]json.RawMessage
					_ = json.Unmarshal([]byte(tc.auth), &authEnvelope)
					w.Write([]byte(`{"setup":` + strings.TrimSuffix(tc.setup, "}") + `,"auth":` + string(authEnvelope["auth"]) + `}}`))
				default:
					t.Error("unadmitted route")
				}
			}))
			defer s.Close()
			receiver := lifetime.NewReceiver()
			ctx := lifetime.WithReceiver(context.Background(), receiver)
			status, err := ReadOnboardingPolicy(ctx, s.URL)
			if (err != nil) != tc.bad {
				t.Fatalf("unexpected policy outcome: %v", err)
			}
			if err != nil && strings.Contains(err.Error(), "sentinel") {
				t.Fatal("payload exposed")
			}
			if !tc.bad && calls != 2 {
				t.Fatal("missing public reads")
			}
			if tc.name == "blank" && !status.SetupRequired {
				t.Fatal("blank vault lost")
			}
			if tc.name == "established" && (status.SetupRequired || status.FirstRunPending) {
				t.Fatal("operational absent Broker reopened acknowledged first-run")
			}
			if tc.name == "configured-pending" && !status.FirstRunPending {
				t.Fatal("pending ack lost to configured identity")
			}
			if tc.name == "pending" && !status.FirstRunPending {
				t.Fatal("pending acknowledgement lost")
			}
		})
	}
}
func TestOnboardingRefusesRedirect(t *testing.T) {
	calls := 0
	destination := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { calls++ }))
	defer destination.Close()
	s := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { http.Redirect(w, r, destination.URL, 302) }))
	defer s.Close()
	ctx := lifetime.WithReceiver(context.Background(), lifetime.NewReceiver())
	if _, err := ReadOnboardingPolicy(ctx, s.URL); err == nil || calls != 0 {
		t.Fatal("redirect admitted")
	}
}

func TestOnboardingRetainsEitherPositiveGateOnSiblingFailure(t *testing.T) {
	for _, route := range []string{"/api/setup/status", "/api/runtime/security"} {
		t.Run(route, func(t *testing.T) {
			s := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Path != route {
					w.WriteHeader(503)
					return
				}
				if route == "/api/setup/status" {
					w.Write([]byte(`{"setup":{"contractVersion":"service-lasso.setup-status.v1","setupMode":true,"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":false}}}}`))
				} else {
					w.Write([]byte(`{"auth":{"contractVersion":"service-lasso.auth-status.v1","policy":{"firstRunPending":true}}}`))
				}
			}))
			defer s.Close()
			ctx := lifetime.WithReceiver(context.Background(), lifetime.NewReceiver())
			status, err := ReadOnboardingPolicy(ctx, s.URL)
			if err == nil || !status.SetupRequired && !status.FirstRunPending {
				t.Fatal("positive gate discarded with failed sibling")
			}
		})
	}
}
