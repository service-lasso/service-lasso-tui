package app

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func signalFixture274() (operatorModel, time.Time) {
	m := stackFixture()
	now := time.Date(2026, 12, 15, 10, 0, 0, 0, time.UTC)
	m.observationClock = func() time.Time { return now }
	m.binding = selectedOperatorTestContext("a")
	m.acceptPageSelection(m.ticket())
	m.discovery.Capabilities = append(m.discovery.Capabilities, api.OperatorCapability{ID: "read_inbox", Availability: api.OperatorAvailability{Supported: true, Available: true}})
	s := fleetSignalState{epoch: m.epoch, binding: m.binding, poll: observationPoll{Observed: now}, receipt: now}
	s.inbox = api.OperatorPage[api.OperatorInboxRow]{SnapshotID: "inbox", ExpiresAt: "2099-01-01T00:00:00.000Z", Rows: []api.OperatorInboxRow{{Status: "unread", Visibility: "visible"}, {Status: "read", Visibility: "visible"}, {Status: "unread", Visibility: "hidden"}}}
	port := 8080
	s.network = api.OperatorPage[api.OperatorNetworkRow]{SnapshotID: "network", ExpiresAt: s.inbox.ExpiresAt, Rows: []api.OperatorNetworkRow{{Port: &port, Allocated: true}, {Port: &port, Allocated: true}}}
	s.routes = api.OperatorPage[api.OperatorRoutesRow]{SnapshotID: "routes", ExpiresAt: s.inbox.ExpiresAt, Rows: []api.OperatorRoutesRow{{Traefik: &api.OperatorRouteTraefik{EntryPoints: []string{"web", "websecure"}}}, {Traefik: &api.OperatorRouteTraefik{EntryPoints: []string{"web"}}}}}
	s.broker = api.OperatorPage[api.OperatorSecretsBrokerRow]{SnapshotID: "broker", ExpiresAt: s.inbox.ExpiresAt}
	m.headerInbox = s
	m.fleetSignals = s
	return m, now
}
func TestFleetSignalScopeFreshnessAndNoInventedHealth(t *testing.T) {
	m, now := signalFixture274()
	if m.fleetInboxLabel() != "1 visible unread" || m.fleetPortDetail() != "1 allocated: 8080" || m.fleetTraefikLabel() != "2 intent EP" || m.fleetBrokerLabel() != "read available" {
		t.Fatal("lost explicit source scopes")
	}
	for _, change := range []string{"partial", "truncated", "expired", "denied", "actor", "connection", "old", "clock"} {
		t.Run(change, func(t *testing.T) {
			x := m
			switch change {
			case "partial":
				next := "next"
				x.headerInbox.inbox.NextCursor = &next
			case "truncated":
				x.headerInbox.inbox.Truncated = true
			case "expired":
				x.headerInbox.inbox.ExpiresAt = "2020-01-01T00:00:00.000Z"
			case "denied":
				x.headerInbox.err = &api.OperatorPublicError{Code: "permission_denied"}
			case "actor":
				x.binding = selectedOperatorTestContext("b")
			case "connection":
				x.epoch++
			case "old":
				x.headerInbox.receipt = now.Add(-11 * time.Second)
			case "clock":
				x.headerInbox.receipt = now.Add(time.Second)
			}
			want := "? visible unread"
			if change == "partial" || change == "truncated" {
				want = "1+ visible unread"
			}
			if got := x.fleetInboxLabel(); got != want {
				t.Fatalf("%s: %s", change, got)
			}
		})
	}
}
func TestFleetSignalLateAdmissionAndFailureClear(t *testing.T) {
	m, now := signalFixture274()
	m.headerInbox.poll.InFlight = true
	m.headerInbox.poll.Serial = 8
	result := operatorFleetSignalsLoaded{state: m.headerInbox, serial: 8}
	result.state.inbox.Rows = []api.OperatorInboxRow{{Status: "unread", Visibility: "visible"}, {Status: "unread", Visibility: "visible"}}
	for _, change := range []string{"serial", "actor", "connection"} {
		x := m
		bad := result
		switch change {
		case "serial":
			bad.serial--
		case "actor":
			bad.state.binding = selectedOperatorTestContext("b")
		case "connection":
			bad.state.epoch++
		}
		x.acceptFleetSignals(bad, now)
		if x.fleetInboxLabel() != "1 visible unread" || !x.headerInbox.poll.InFlight {
			t.Fatal("late result changed current read")
		}
	}
	m.journey = "detail"
	m.service = "other"
	m.request++
	m.acceptFleetSignals(result, now)
	if m.fleetInboxLabel() != "2 visible unread" {
		t.Fatal("header read incorrectly bound to visible service/page request")
	}
	m.headerInbox.poll.InFlight = true
	m.headerInbox.poll.Serial = 9
	result.state = m.headerInbox
	result.serial = 9
	result.err = &api.OperatorPublicError{Code: "binding_stale"}
	m.acceptFleetSignals(result, now)
	if m.fleetInboxLabel() != "? visible unread" || len(m.headerInbox.inbox.Rows) != 0 || m.headerInbox.poll.InFlight {
		t.Fatal("failed context retained header counts")
	}
}
func TestFleetHeaderPollUsesSeparateVisibleRead(t *testing.T) {
	for _, drift := range []bool{false, true} {
		t.Run(fmt.Sprint(drift), func(t *testing.T) {
			m, now := signalFixture274()
			m.headerInbox = fleetSignalState{}
			m.ctx = context.Background()
			m.journey = "detail"
			m.service = "selected"
			m.filters = map[string]string{"inbox": "hidden"}
			m.inbox.Rows = []api.OperatorInboxRow{{RowID: "must-preserve"}}
			contexts, reads := 0, 0
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.Method != "GET" {
					t.Error("poll mutated source")
				}
				switch r.URL.Path {
				case "/api/operator/v2/reconciliation-context":
					contexts++
					binding := m.binding
					if drift && contexts > 1 {
						binding = selectedOperatorTestContext("b")
					}
					json.NewEncoder(w).Encode(map[string]any{"contractVersion": "service-lasso-durable-reconciliation-context.v1", "context": binding})
				case "/api/operator/v2/inbox":
					reads++
					if r.URL.Query().Get("serviceId") != "" || r.URL.Query().Get("filter") != "unread" || r.URL.Query().Get("cursor") != "" {
						t.Error("header inherited selected Activity scope")
					}
					json.NewEncoder(w).Encode(api.OperatorEnvelope[api.OperatorPage[api.OperatorInboxRow]]{ContractVersion: api.OperatorContract, RequestID: "request", GeneratedAt: "2026-12-15T10:00:00.000Z", Data: api.OperatorPage[api.OperatorInboxRow]{SnapshotID: "header", SourceRevision: "source", Rows: []api.OperatorInboxRow{}, ExpiresAt: "2099-01-01T00:00:00.000Z"}})
				default:
					t.Errorf("unexpected route %s", r.URL.Path)
				}
			}))
			defer server.Close()
			m.client, _ = api.NewClient(server.URL, server.Client(), "fixture-token")
			cmd := m.observeFleetSignals(now, false)
			if cmd == nil {
				t.Fatal("header poll not scheduled")
			}
			if m.observeFleetSignals(now, false) != nil {
				t.Fatal("overlapping poll")
			}
			msg := cmd().(operatorFleetSignalsLoaded)
			m.acceptFleetSignals(msg, now)
			want := "0 visible unread"
			if drift {
				want = "? visible unread"
			}
			if got := m.fleetInboxLabel(); got != want {
				t.Fatalf("%s, err=%v", got, msg.err)
			}
			if contexts != 2 || reads != 1 || m.inbox.Rows[0].RowID != "must-preserve" || m.filters["inbox"] != "hidden" || m.service != "selected" {
				t.Fatal("header changed page ownership")
			}
			if !drift && m.observeFleetSignals(now.Add(time.Second), false) != nil {
				t.Fatal("poll ignored cadence")
			}
		})
	}
}
func TestStackParityGoldenFrames(t *testing.T) {
	for _, size := range [][2]int{{80, 24}, {120, 36}} {
		t.Run(fmt.Sprintf("%dx%d", size[0], size[1]), func(t *testing.T) {
			t.Setenv("NO_COLOR", "1")
			frames := []string{}
			for _, state := range []string{"success", "loading", "empty", "unavailable", "partial"} {
				m, now := signalFixture274()
				m.width, m.height = size[0], size[1]
				switch state {
				case "loading":
					m.loading = true
					m.headerInbox = fleetSignalState{}
					m.fleetSignals = fleetSignalState{}
				case "empty":
					m.services.Rows = nil
					m.headerInbox.inbox.Rows = nil
				case "unavailable":
					m.headerInbox.err = &api.OperatorPublicError{Code: "permission_denied"}
					m.fleetSignals.networkErr = m.headerInbox.err
					m.fleetSignals.brokerErr = m.headerInbox.err
					m.fleetSignals.routesErr = m.headerInbox.err
				case "partial":
					next := "next"
					m.headerInbox.inbox.NextCursor = &next
					m.fleetSignals.network.NextCursor = &next
					m.fleetSignals.routes.NextCursor = &next
					m.services.Complete = false
				}
				_ = now
				view := ansi.Strip(m.View())
				assertScreenBounds(t, view, size[0], size[1])
				for _, label := range []string{"Stack › Services", "▌ 1 Stack", "› Services", "NAME", "STATE", "? help"} {
					if !strings.Contains(view, label) {
						t.Fatalf("missing new header/rail/table %q for %s\n%s", label, state, view)
					}
				}
				for _, noise := range []string{"LISTEN PORTS", "INBOX UNREAD", "BROKER", "TRAEFIK", "CORE UPTIME", "Unavailable", "N/A", "N/R", "Pending", "not reported", "unknown"} {
					if strings.Contains(view, noise) {
						t.Fatalf("noise %q remained in %s\n%s", noise, state, view)
					}
				}
				if (state == "success" || state == "partial") && !strings.Contains(view, "unread") {
					t.Fatalf("known unread count omitted\n%s", view)
				}
				if state != "success" && state != "partial" && strings.Contains(view, "unread") {
					t.Fatalf("unknown unread count shown\n%s", view)
				}
				frames = append(frames, "=== "+state+" ===\n"+view)
			}
			teatest.RequireEqualOutput(shellGoldenTB{t}, []byte(strings.Join(frames, "\n\n")))
		})
	}
}

func TestStackParityNeverAdmitsSyntheticEndpointCopy(t *testing.T) {
	m := serviceDetailsModel(120, 36)
	m.journey = "endpoints"
	port := 8080
	m.endpoints.Rows = []api.OperatorEndpoint{{Label: "public", Protocol: "http", Port: &port, Availability: api.OperatorAvailability{Supported: true, Available: true}}}
	m.acceptPageSelection(m.ticket())
	for _, binding := range m.bindingDeclarations() {
		for _, key := range binding.Keys {
			if key == "y" || key == "o" && strings.Contains(strings.ToLower(binding.Label), "browser") {
				t.Fatal("endpoint metadata admitted synthetic URL copy/open")
			}
		}
	}
	for _, status := range []string{"unknown", "not_checked", "unavailable", "installed"} {
		if stackUpdateLabel(api.OperatorService{UpdateStatus: status}) != "?" {
			t.Fatal("unknown update observation promoted")
		}
	}
	if stackUpdateLabel(api.OperatorService{UpdateStatus: "update_available"}) != "yes" {
		t.Fatal("positive update observation lost")
	}
}

func TestFleetInboxRevocationSuppressesWhileOverlayPausesReads(t *testing.T) {
	m, _ := signalFixture274()
	m.helpOpen = true
	for i := range m.discovery.Capabilities {
		if m.discovery.Capabilities[i].ID == "read_inbox" {
			m.discovery.Capabilities[i].Availability.Available = false
		}
	}
	if m.fleetInboxLabel() != "? visible unread" {
		t.Fatal("revoked discovery retained inbox count under overlay")
	}
}
func TestStackFavoriteStripFitsLongMultipleFavorites(t *testing.T) {
	for _, width := range []int{80, 120, 140, 160} {
		m, _ := signalFixture274()
		m.width, m.height = width, 36
		for i := 0; i < 20; i++ {
			s := operatorJourneyService(fmt.Sprintf("favorite-with-a-long-identity-%02d", i))
			m.services.Rows = append(m.services.Rows, s)
		}
		for _, s := range m.services.Rows {
			fav := true
			m.acceptMetadata(operatorMetaObservation{Key: operatorMetaKey{Connection: m.epoch, Binding: m.binding, Service: s.ServiceID, Generation: s.Generation}, Value: api.OperatorMeta{ServiceID: s.ServiceID, Favorite: &fav, Availability: api.OperatorAvailability{Supported: true, Available: true}}})
		}
		view := ansi.Strip(m.View())
		assertScreenBounds(t, view, width, 36)
		if !strings.Contains(view, "★ demo-api") || !strings.Contains(view, "Inspector · demo-api") {
			t.Fatal("favorite glyph or inspector missing")
		}
		if strings.Contains(view, "Favorites") || strings.Contains(view, "ID: demo-api") {
			t.Fatal("retired favorite strip or inspector remained")
		}
	}
}

func TestFleetBrokerUnavailableKeepsIndependentAllocatedObservation(t *testing.T) {
	m, now := signalFixture274()
	m.fleetSignals.poll.InFlight = true
	m.fleetSignals.poll.Serial = 5
	result := operatorFleetSignalsLoaded{state: m.fleetSignals, stack: true, serial: 5}
	result.state.brokerErr = &api.OperatorError{Status: 503}
	result.state.broker = api.OperatorPage[api.OperatorSecretsBrokerRow]{}
	m.acceptFleetSignals(result, now)
	if m.fleetBrokerLabel() != "unavailable" || m.fleetAllocatedLabel() != "1 allocated" || m.fleetTraefikLabel() != "2 intent EP" {
		t.Fatal("Broker503 erased separate admitted projections or became ready")
	}
	for _, s := range []string{"yes", "no", "unknown"} {
		m.services.Rows = append(m.services.Rows, api.OperatorService{ServiceID: "@traefik", Running: s})
		want := map[string]string{"yes": "process up", "no": "process down", "unknown": "process N/R"}[s]
		if m.fleetTraefikProcess() != want {
			t.Fatal("proxy process summary promoted health or lost unknown")
		}
		m.services.Rows = m.services.Rows[:len(m.services.Rows)-1]
	}
}
