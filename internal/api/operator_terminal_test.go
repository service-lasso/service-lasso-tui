package api

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

func terminalTestID(size int, b byte) string {
	return base64.RawURLEncoding.EncodeToString([]byte(strings.Repeat(string(b), size)))
}

func terminalTestResult[T any](w http.ResponseWriter, data T) {
	_ = json.NewEncoder(w).Encode(OperatorEnvelope[T]{
		ContractVersion: OperatorContract, RequestID: "terminal-test",
		GeneratedAt: time.Now().UTC().Format(operatorUTC), Data: data,
	})
}

func TestOperatorTerminalBoundTransientTransport(t *testing.T) {
	service, session, generation := "echo", terminalTestID(24, 1), "generation"
	viewer, controller := terminalTestID(32, 2), terminalTestID(32, 3)
	plan, confirm := "terminal-plan-"+terminalTestID(32, 4), "terminal-confirm-"+terminalTestID(32, 5)
	phrase := "ENABLE TERMINAL INPUT 0123456789abcdef"
	var calls []string

	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		const prefix = "/api/operator/v2/services/echo/terminal"
		route, valid := strings.CutPrefix(r.URL.Path, prefix)
		if !valid || r.Header.Get("x-service-lasso-admin-token") != "connection-token" {
			t.Errorf("wrong terminal path or authentication")
			w.WriteHeader(http.StatusNotFound)
			return
		}
		calls = append(calls, route)
		if route != "" && route != "/attach" && r.Header.Get(terminalViewerHeader) != viewer {
			t.Error("missing bound viewer")
		}
		control := route == "/input" || route == "/resize"
		if got := r.Header.Get(terminalControllerHeader); (control && got != controller) || (!control && got != "") {
			t.Error("incorrect controller header state")
		}
		request, err := io.ReadAll(r.Body)
		if err != nil {
			t.Error("request read failed")
		}
		switch route {
		case "":
			terminalTestResult(w, TerminalMetadata{ServiceID: service, SessionID: &session,
				Generation: generation, Availability: OperatorAvailability{Supported: true, Available: true},
				Rows: 24, Cols: 80, ReadOnly: true, InputAllowed: true})
		case "/attach":
			if string(request) != "{}" {
				t.Error("attach must send exactly an empty object")
			}
			terminalTestResult(w, terminalAttach{ServiceID: service, SessionID: session, Generation: generation,
				LeaseToken: viewer, ReadOnly: true, ExpiresAt: time.Now().UTC().Add(time.Minute).Format(operatorUTC), Rows: 24, Cols: 80})
		case "/input/preview":
			expires := time.Now().UTC().Add(time.Second * 30).Format(operatorUTC)
			terminalTestResult(w, terminalPreview{ServiceID: service, SessionID: session, Generation: generation,
				ActionID: "terminal_input_enable", PlanID: plan, Effects: []string{"enable_terminal_input"}, ExpiresAt: expires,
				Confirmation: terminalConfirmation{Required: true, ID: confirm, PhraseKey: phrase, ExpiresAt: expires}})
		case "/input/enable":
			var fields map[string]string
			if json.Unmarshal(request, &fields) != nil || len(fields) != 3 || fields["planId"] != plan ||
				fields["confirmationId"] != confirm || fields["confirmationResponse"] != phrase {
				t.Error("approval was not the exact ephemeral Core confirmation")
			}
			terminalTestResult(w, terminalEnable{ServiceID: service, SessionID: session, Generation: generation,
				ControllerToken: controller, ExpiresAt: time.Now().UTC().Add(time.Second * 45).Format(operatorUTC)})
		case "/input":
			if string(request) != `{"dataBase64":"ZQ=="}` {
				t.Error("input did not carry exactly one encoded byte")
			}
			terminalTestResult(w, terminalInputResult{ServiceID: service, Accepted: true, ByteLength: 1})
		case "/resize":
			terminalTestResult(w, terminalResizeResult{ServiceID: service, Resized: true, Rows: 32, Cols: 120})
		case "/input/disable":
			terminalTestResult(w, map[string]any{"serviceId": service, "readOnly": true})
		case "/output":
			output := terminalOutput{ServiceID: service, SessionID: session, Generation: generation, Closed: true, Rows: 32, Cols: 120,
				RetainedStart: 2, LatestSequence: 3}
			switch r.URL.Query().Get("after") {
			case "0":
				output.Sequence, output.Gap = 2, true
				output.Frames = []terminalFrame{{Sequence: 2, DataBase64Parts: []string{"bw=="}}}
			case "2":
				output.Sequence = 3
				output.Frames = []terminalFrame{{Sequence: 3, DataBase64Parts: []string{"aw=="}}}
			default:
				t.Error("unexpected continuation cursor")
			}
			terminalTestResult(w, output)
		case "/detach":
			terminalTestResult(w, map[string]any{"serviceId": service, "detached": true})
		default:
			w.WriteHeader(http.StatusNotFound)
		}
	}))
	defer server.Close()

	client, err := NewClient(server.URL, server.Client(), "connection-token")
	if err != nil {
		t.Fatal(err)
	}
	receiver := lifetime.NewReceiver()
	ctx := lifetime.WithReceiver(context.Background(), receiver)
	metadata, err := client.OperatorTerminalMetadata(ctx, service)
	if err != nil {
		t.Fatal(err)
	}
	attachment, _, err := client.OperatorTerminalAttach(ctx, metadata)
	if err != nil || attachment.InputEnabled() {
		t.Fatal("read-only attachment unavailable", err)
	}
	size := TerminalSize{Rows: 32, Cols: 120}
	if attachment.Input(ctx, []byte("e")) == nil || attachment.Resize(ctx, size) == nil || attachment.EnableInput(ctx) == nil {
		t.Fatal("unconfirmed controller action was admitted")
	}
	if _, err := attachment.PreviewInput(ctx); err != nil {
		t.Fatal(err)
	}
	if err := attachment.EnableInput(ctx); err != nil {
		t.Fatal(err)
	}
	if err := attachment.Input(ctx, []byte("e")); err != nil {
		t.Fatal(err)
	}
	if err := attachment.Resize(ctx, size); err != nil {
		t.Fatal(err)
	}
	if err := attachment.DisableInput(ctx); err != nil || attachment.InputEnabled() {
		t.Fatal("controller retained after disable", err)
	}
	var output []byte
	var gaps int
	consume := func(gap bool, data []byte) {
		if gap {
			gaps++
		}
		output = append(output, data...)
	}
	page, err := attachment.ReadOutput(ctx, 0, consume)
	if err != nil || !page.Closed || page.Sequence != 2 || page.LatestSequence != 3 || page.Size != size {
		t.Fatalf("first page metadata invalid: %+v, %v", page, err)
	}
	page, err = attachment.ReadOutput(ctx, page.Sequence, consume)
	if err != nil || !page.Closed || page.Sequence != page.LatestSequence || string(output) != "ok" || gaps != 1 {
		t.Fatal("closed tail was not drained", err)
	}
	if err := attachment.Detach(ctx); err != nil || attachment.token != "" || attachment.controller != "" || attachment.preview.PlanID != "" {
		t.Fatal("detach retained session state", err)
	}
	expected := []string{"", "/attach", "/input/preview", "/input/enable", "/input", "/resize", "/input/disable", "/output", "/output", "/detach"}
	if strings.Join(calls, ",") != strings.Join(expected, ",") {
		t.Fatalf("unexpected terminal route calls: %v", calls)
	}
	receiver.Join()
	if err := receiver.Inspect(func(occurrence *lifetime.Original) {
		t.Errorf("terminal transport enrolled an original: %s", occurrence.Source)
	}); err != nil {
		t.Fatal(err)
	}
}

func TestOperatorTerminalOutputRejectsMalformedPage(t *testing.T) {
	viewer := &TerminalViewer{serviceID: "echo", sessionID: "session", generation: "generation"}
	makePage := func() terminalOutput {
		return terminalOutput{ServiceID: "echo", SessionID: "session", Generation: "generation", Rows: 24, Cols: 80,
			Sequence: 2, LatestSequence: 3, RetainedStart: 2, Gap: true,
			Frames: []terminalFrame{{Sequence: 2, DataBase64Parts: []string{"ZQ=="}}}}
	}
	for label, edit := range map[string]func(*terminalOutput){
		"wrong session":          func(p *terminalOutput) { p.SessionID = "another" },
		"wrong generation":       func(p *terminalOutput) { p.Generation = "another" },
		"gap not reported":       func(p *terminalOutput) { p.Gap = false },
		"empty nonterminal page": func(p *terminalOutput) { p.Frames = nil; p.Sequence = 1 },
		"skipped sequence":       func(p *terminalOutput) { p.Frames[0].Sequence = 3; p.Sequence = 3 },
		"noncanonical padding":   func(p *terminalOutput) { p.Frames[0].DataBase64Parts[0] = "ZR==" },
		"newline in base64":      func(p *terminalOutput) { p.Frames[0].DataBase64Parts[0] = "ZQ==\r\n\r\n" },
		"oversize page": func(p *terminalOutput) {
			data := make([]byte, 4096/4*3)
			part := base64.StdEncoding.EncodeToString(data)
			p.Frames[0].DataBase64Parts = make([]string, 22)
			for index := range p.Frames[0].DataBase64Parts {
				p.Frames[0].DataBase64Parts[index] = part
			}
		},
	} {
		t.Run(label, func(t *testing.T) {
			page := makePage()
			edit(&page)
			if _, valid := page.decode(viewer, 0); valid {
				t.Fatal("malformed page was accepted")
			}
		})
	}
	page := makePage()
	page.Frames = []terminalFrame{}
	page.RetainedStart, page.Sequence = 4, 3
	if _, ok := page.decode(viewer, 0); !ok {
		t.Fatal("empty retained gap failed to advance to the snapshot end")
	}
}

func TestOperatorTerminalDoesNotFollowCredentialRedirect(t *testing.T) {
	trap := httptest.NewServer(http.HandlerFunc(func(http.ResponseWriter, *http.Request) {
		t.Error("redirect reached another endpoint")
	}))
	defer trap.Close()
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, trap.URL, http.StatusTemporaryRedirect)
	}))
	defer server.Close()
	client, err := NewClient(server.URL, server.Client(), "test-admin")
	if err != nil {
		t.Fatal(err)
	}
	_, err = client.OperatorTerminalMetadata(context.Background(), "echo")
	var failure *OperatorError
	if !errors.As(err, &failure) || failure.Status != http.StatusTemporaryRedirect || failure.Unwrap() != nil || failure.response != nil {
		t.Fatal("redirect failure retained unsafe details or was accepted", err)
	}
}

func TestOperatorTerminalAdmitsFiniteCoreErrorWithoutItsOriginal(t *testing.T) {
	for name, unknownField := range map[string]bool{"Core envelope": false, "unknown field": true} {
		t.Run(name, func(t *testing.T) {
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
				w.WriteHeader(http.StatusConflict)
				envelope := map[string]any{
					"contractVersion": OperatorContract,
					"requestId":       "terminal-test",
					"generatedAt":     time.Now().UTC().Format(operatorUTC),
					"error": operatorErrorBody{Code: "binding_stale", MessageKey: "operator.error.binding_stale",
						Retryability: "new_preview", FieldErrors: []OperatorFieldError{}},
				}
				if unknownField {
					envelope["unsafe"] = "private-fixture-marker"
				}
				_ = json.NewEncoder(w).Encode(envelope)
			}))
			defer server.Close()
			client, err := NewClient(server.URL, server.Client(), "test-admin")
			if err != nil {
				t.Fatal(err)
			}
			_, err = client.OperatorTerminalMetadata(context.Background(), "echo")
			var refusal *OperatorPublicError
			var fallback *OperatorError
			if !unknownField {
				if !errors.As(err, &refusal) || refusal.Code != "binding_stale" || refusal.RequestID != "" || refusal.response != nil {
					t.Fatal("closed Core error was not admitted without private details")
				}
			} else if !errors.As(err, &fallback) || fallback.Unwrap() != nil || fallback.response != nil ||
				strings.Contains(fallback.Error(), "private-fixture-marker") {
				t.Fatal("unrecognized content escaped the private transport")
			}
		})
	}
}
