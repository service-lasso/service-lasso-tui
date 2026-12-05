package api

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
)

func TestOperatorDiscoveryAdmitsOnlyScopedMetadataCAS(t *testing.T) {
	capability := OperatorCapability{
		ID:                  "service_meta_patch",
		Availability:        OperatorAvailability{Supported: true, Available: true},
		RequiredProfile:     "operator",
		RequiredScopes:      []string{"service-lasso:read", "service-lasso:config:write"},
		ConfirmationPolicy:  "none",
		BindingRequirements: []string{"metadata_revision"},
	}
	discovery := OperatorDiscovery{
		MetadataRevision: "projection-meta", ModelEpoch: "projection-model",
		SupportedJourneys: []string{"overview"}, MutationSemantics: "unavailable",
		Limits:       OperatorLimits{65536, 262144, 8192, 16, 8192, 128, 4096, 128, 512, 256, 1024, 100, 4096},
		Capabilities: []OperatorCapability{capability},
	}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, req *http.Request) {
		if req.Method != "GET" || req.URL.Path != "/api/operator/v2/discovery" || req.URL.RawQuery != "metadata=cas" {
			t.Error("metadata CAS negotiation missing")
			w.WriteHeader(http.StatusBadRequest)
			return
		}
		json.NewEncoder(w).Encode(OperatorEnvelope[OperatorDiscovery]{
			ContractVersion: OperatorContract, RequestID: "request", GeneratedAt: "2026-12-05T13:00:00.000Z", Data: discovery,
		})
	}))
	defer server.Close()
	client, err := NewClient(server.URL, server.Client(), "")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := client.OperatorDiscovery(t.Context()); err != nil {
		t.Fatal(err)
	}
	discovery.Capabilities[0].BindingRequirements = []string{"definition_revision"}
	if discovery.Valid() {
		t.Fatal("a different revision binding granted metadata CAS")
	}
	capability.ID = "config_patch"
	discovery.Capabilities[0] = capability
	if discovery.Valid() {
		t.Fatal("metadata CAS enabled unrelated configuration mutations")
	}
}

func TestOperatorVariablesAcceptClosedProjectionResolution(t *testing.T) {
	for _, resolution := range []string{"set", "unset", "masked", "configured", "resolved", "unresolved", "unavailable"} {
		if !operatorVariableValid(OperatorVariable{Name: "FIXTURE", Scope: "runtime", Resolution: resolution}) {
			t.Errorf("unexpected refusal of resolution %s", resolution)
		}
	}
	if operatorVariableValid(OperatorVariable{Name: "FIXTURE", Scope: "runtime", Resolution: "plain_text"}) {
		t.Fatal("unrecognized resolution admitted")
	}
}
