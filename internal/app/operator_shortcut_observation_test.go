package app

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestAction269SameScopeObservationReleasesOwnedShortcutRead(t *testing.T) {
	for _, key := range []string{"S", "X", "R", "L", "D"} {
		for _, escape := range []bool{false, true} {
			t.Run(key+map[bool]string{true: "Escape", false: "Continue"}[escape], func(t *testing.T) {
				m := stackFixture()
				m.ctx = context.Background()
				m.journey = "lifecycle"
				if key == "D" {
					m.journey = "removal"
				}
				m.acceptPageSelection(m.ticket())
				old := m.ticket()
				scope := m.observationScope()
				m.setObservation(scope, observationPoll{InFlight: true, Serial: 5})
				reads, executes := 0, 0
				server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
					if r.Method != "GET" {
						executes++
						w.WriteHeader(503)
						return
					}
					var data any
					switch {
					case strings.HasSuffix(r.URL.Path, "/lifecycle-availability"):
						reads++
						data = operatorReloadLifecycleFixture()
					case strings.HasSuffix(r.URL.Path, "/removal-form"):
						reads++
						data = operatorRemovalFormFixture(nil)
					case strings.HasSuffix(r.URL.Path, "/action-form"):
						data = api.OperatorActionForm{ServiceID: m.service, DefinitionRevision: "definition", Actions: []api.OperatorAction{}, Availability: api.OperatorAvailability{Supported: true, Available: true}}
					default:
						w.WriteHeader(404)
						return
					}
					json.NewEncoder(w).Encode(api.OperatorEnvelope[any]{ContractVersion: api.OperatorContract, RequestID: "fresh", GeneratedAt: "2026-10-08T00:00:00.000Z", Data: data})
				}))
				defer server.Close()
				m.client, _ = api.NewClient(server.URL, server.Client(), "fixture-token")
				m, cmd := shortcutKey(m, key)
				if cmd != nil || !m.queuedServiceShortcutRead() || m.navigationLevel() != 3 || !strings.Contains(m.View(), "Reading Core availability and preview") {
					t.Fatal("shortcut did not retain queued loading owner")
				}
				queued := m.ticket()
				if escape {
					next, _ := m.Update(registryKey("esc"))
					m = next.(operatorModel)
					if m.current(queued) || m.queuedServiceShortcutRead() {
						t.Fatal("Escape retained queued task ownership")
					}
				}
				// A cancelled background transport may settle late; its bytes never become
				// the shortcut's availability or advance a preview.
				cmd = m.acceptObservation(operatorObserved{Scope: scope, Ticket: old, Serial: 5, Loaded: operatorLoaded{Ticket: old, Err: context.Canceled}}, time.Now())
				if cmd == nil || !m.loading {
					t.Fatal("foreground read was dropped when old transport retired")
				}
				loaded := cmd().(operatorLoaded)
				if loaded.Err != nil {
					t.Fatal(loaded.Err)
				}
				next, preview := m.Update(loaded)
				m = next.(operatorModel)
				if reads != 1 || executes != 0 {
					t.Fatalf("reads=%d executes=%d", reads, executes)
				}
				if escape {
					if preview != nil {
						if _, ok := preview().(operatorWorkspaceTick); !ok {
							t.Fatal("late release scheduled a task instead of the visible read-only header")
						}
					}
					if m.navigationLevel() != 2 || m.draft.Dirty || m.serviceShortcutAction != "" {
						t.Fatal("late release reopened escaped task")
					}
				} else if preview == nil || !m.draft.Dirty || m.draft.Action != serviceActionForKey(key) || m.draft.Sent || m.draft.Preview != nil {
					t.Fatal("fresh read did not prepare exactly the owned preview")
				}
				if m.cancel != nil {
					m.cancel()
				}
			})
		}
	}
}

func TestAction269QueuedShortcutRejectsForeignOrDraftOwnership(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey = "lifecycle"
	m.acceptPageSelection(m.ticket())
	m.setObservation(m.observationScope(), observationPoll{InFlight: true, Serial: 5})
	m, _ = shortcutKey(m, "L")
	pending := m.observations[m.observationScope()].Pending
	if !m.ownsServiceShortcutRead(pending) {
		t.Fatal("fixture not owned")
	}
	for _, change := range []string{"cursor", "ticket", "action", "origin", "draft", "sent", "journey"} {
		n := m
		p := *pending
		switch change {
		case "cursor":
			v := "next"
			p.Cursor = &v
		case "ticket":
			p.Ticket.Request++
		case "action":
			n.pendingLifecycleAction = "service_start"
		case "origin":
			n.reloadShortcutOrigin = nil
		case "draft":
			n.draft.Dirty = true
		case "sent":
			n.draft.Sent = true
		case "journey":
			n.journey = "logs"
		}
		if n.ownsServiceShortcutRead(&p) {
			t.Fatalf("admitted %s ownership", change)
		}
	}
}

func TestAction269FleetStartStageQueuedReadRetiresWithoutGhostTask(t *testing.T) {
	for _, escape := range []bool{false, true} {
		m := stackFixture()
		m.ctx = context.Background()
		m.journey, m.service = "fleet", ""
		m.acceptPageSelection(m.ticket())
		old := m.ticket()
		scope := m.observationScope()
		m.setObservation(scope, observationPoll{InFlight: true, Serial: 5})
		m.invalidate()
		m.fleetRestart = &operatorFleetRestart{Epoch: m.epoch, Binding: m.binding, StopID: "durable-stop", Readback: true, StopSucceeded: true, AwaitingStart: true}
		m.fleetShortcutAction = api.OperatorStartAll
		m.navigationTaskOpen = true
		if m.load(nil) != nil || m.observations[scope].Pending == nil {
			t.Fatal("Start stage did not queue behind runtime observation")
		}
		if escape {
			next, _ := m.Update(registryKey("esc"))
			m = next.(operatorModel)
		}
		command := m.acceptObservation(operatorObserved{Scope: scope, Ticket: old, Serial: 5, Loaded: operatorLoaded{Ticket: old, Err: context.Canceled}}, time.Now())
		if escape {
			if m.navigationLevel() == 3 || m.fleetRestart != nil || m.draft.Dirty {
				t.Fatal("late Fleet release revived declined Start")
			}
			continue
		}
		if command == nil || !m.loading {
			t.Fatal("queued independent Start availability lost")
		}
		next, preview := m.Update(operatorLoaded{Ticket: m.ticket(), Data: *fleetAppFixture(true, false)})
		m = next.(operatorModel)
		if preview == nil || !m.draft.Dirty || m.draft.Action != api.OperatorStartAll || m.draft.Sent {
			t.Fatal("Start stage did not retain independent preview")
		}
		if m.cancel != nil {
			m.cancel()
		}
	}
}
