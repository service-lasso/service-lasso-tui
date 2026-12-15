package api

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"time"
)

// OnboardingStatus contains only public policy gates, never operator identity.
type OnboardingStatus struct{ SetupRequired, FirstRunPending bool }

var errOnboarding = errors.New("public setup policy unavailable")

// ReadOnboardingPolicy has no credential argument and cannot follow redirects.
// Only these two public GETs are admitted; setup mutations remain browser-owned.
func ReadOnboardingPolicy(ctx context.Context, base string) (OnboardingStatus, error) {
	u, err := parseBaseURL(base)
	if err != nil {
		return OnboardingStatus{}, errOnboarding
	}
	client := &http.Client{Timeout: 5 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	var auth struct {
		Auth publicOnboardingAuth `json:"auth"`
	}
	var envelope struct {
		Setup publicOnboardingSetup `json:"setup"`
	}
	setup := &envelope.Setup
	read := func(path string, target any) error {
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, u.String()+path, nil)
		if err != nil {
			return errOnboarding
		}
		c := &Client{http: client, baseURL: u.String()}
		occurrence, enrollErr := c.beginRequest(ctx, http.MethodGet, path, nil)
		if enrollErr != nil {
			return errOnboarding
		}
		occurrence.Request = req
		response, err := client.Do(req)
		occurrence.Response = response
		if err != nil {
			occurrence.Failure = err
			return errOnboarding
		}
		occurrence.Observation = &operatorResponseObservation{}
		raw, err, _ := readObservedResponse(occurrence.Observation, response, 256*1024)
		occurrence.Destination = target
		if err != nil || len(raw) > 256*1024 || response.StatusCode != http.StatusOK {
			return errOnboarding
		}
		decoder := json.NewDecoder(bytes.NewReader(raw))
		decoder.DisallowUnknownFields()
		if decoder.Decode(target) != nil {
			return errOnboarding
		}
		var extra any
		if decoder.Decode(&extra) != io.EOF {
			return errOnboarding
		}

		return nil
	}
	setupErr := read("/api/setup/status", &envelope)
	if setupErr == nil && (setup.ContractVersion != "service-lasso.setup-status.v1" || setup.SetupMode == nil || setup.Auth.ContractVersion != "service-lasso.auth-status.v1" || setup.Auth.Policy.FirstRunPending == nil) {
		setupErr = errOnboarding
	}
	authErr := read("/api/runtime/security", &auth)
	if authErr == nil && (auth.Auth.ContractVersion != "service-lasso.auth-status.v1" || auth.Auth.Policy.FirstRunPending == nil) {
		authErr = errOnboarding
	}
	status := OnboardingStatus{}
	if setupErr == nil {
		status.SetupRequired = *setup.SetupMode && !(authErr == nil && establishedOnboardingIdentity(setup.Auth) && establishedOnboardingIdentity(auth.Auth))
		status.FirstRunPending = *setup.Auth.Policy.FirstRunPending
	}
	if authErr == nil {
		status.FirstRunPending = status.FirstRunPending || *auth.Auth.Policy.FirstRunPending
	}
	if setupErr != nil || authErr != nil {
		return status, errOnboarding
	}
	return status, nil
}

// Closed public contracts. Identity metadata is decoded solely to reject private
// additions and is never returned to the presentation owner.
type publicOnboardingAuth struct {
	ContractVersion string `json:"contractVersion"`
	Request         struct {
		ClientAddress *string `json:"clientAddress"`
		Local         bool    `json:"local"`
	} `json:"request"`
	Policy struct {
		BindHost                string `json:"bindHost"`
		RemoteAuthRequired      bool   `json:"remoteAuthRequired"`
		TrustProxyHeaders       bool   `json:"trustProxyHeaders"`
		ZitadelEnabled          bool   `json:"zitadelEnabled"`
		LocalTokenConfigured    bool   `json:"localTokenConfigured"`
		LocalOperatorConfigured bool   `json:"localOperatorConfigured"`
		ForceSso                bool   `json:"forceSso"`
		FirstRunPending         *bool  `json:"firstRunPending"`
		CredentialsAcknowledged bool   `json:"credentialsAcknowledged"`
		IdentityProviders       []struct {
			ID       string  `json:"id"`
			Label    string  `json:"label"`
			Kind     string  `json:"kind"`
			StartURL *string `json:"startUrl"`
		} `json:"identityProviders"`
	} `json:"policy"`
	Actor struct {
		Authenticated bool     `json:"authenticated"`
		Kind          *string  `json:"kind"`
		ActorID       *string  `json:"actorId"`
		Roles         []string `json:"roles"`
		Permissions   []string `json:"permissions"`
	} `json:"actor"`
	Mode     string   `json:"mode"`
	Blockers []string `json:"blockers"`
}
type publicOnboardingSetup struct {
	Auth            publicOnboardingAuth `json:"auth"`
	ContractVersion string               `json:"contractVersion"`
	State           string               `json:"state"`
	SetupMode       *bool                `json:"setupMode"`
	Vault           struct {
		Required bool `json:"required"`
		Ready    bool `json:"ready"`
	} `json:"vault"`
	Operator struct {
		OSUsername     string `json:"osUsername"`
		IdentitySource string `json:"identitySource"`
	} `json:"operator"`
	TrustBoundary struct {
		BindHost                  string   `json:"bindHost"`
		LocalOnly                 bool     `json:"localOnly"`
		LocalhostBootstrapAllowed bool     `json:"localhostBootstrapAllowed"`
		RemoteBootstrapAllowed    bool     `json:"remoteBootstrapAllowed"`
		SetupTokenConfigured      bool     `json:"setupTokenConfigured"`
		Blockers                  []string `json:"blockers"`
	} `json:"trustBoundary"`
}

func establishedOnboardingIdentity(auth publicOnboardingAuth) bool {
	return auth.Policy.CredentialsAcknowledged && (auth.Policy.LocalTokenConfigured || auth.Policy.LocalOperatorConfigured) && auth.Policy.FirstRunPending != nil && !*auth.Policy.FirstRunPending
}
