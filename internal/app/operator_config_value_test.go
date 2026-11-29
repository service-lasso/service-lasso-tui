package app

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestConfigShowsBoundedAdmittedScalarValues(t *testing.T) {
	for _, example := range []struct{ kind, raw, want string }{
		{"boolean", "true", " = true"},
		{"integer", "30", " = 30"},
		{"string", `"stable"`, ` = "stable"`},
		{"enum", `"disabled"`, ` = "disabled"`},
		{"string_array", `["mon","tue"]`, ` = ["mon","tue"]`},
		{"boolean", "null", " = null"},
	} {
		if got := operatorConfigValue(api.OperatorField{Type: example.kind, Value: json.RawMessage(example.raw)}); got != example.want {
			t.Fatalf("%s value %q", example.kind, got)
		}
	}
	for _, kind := range []string{"file_entry", "template_entry", "root_entry"} {
		if got := operatorConfigValue(api.OperatorField{Type: kind, Value: json.RawMessage(`{"content":"private"}`)}); got != "" {
			t.Fatal("non-scalar content entered config row")
		}
	}
	long := operatorConfigValue(api.OperatorField{Type: "string", Value: json.RawMessage(strings.Repeat("é", 200))})
	if ansi.StringWidth(long) > 67 {
		t.Fatal("scalar value exceeded display bound")
	}
	control := operatorConfigValue(api.OperatorField{Type: "string", Value: json.RawMessage("\x1b[2Jvalue")})
	if strings.ContainsRune(control, '\x1b') {
		t.Fatal("terminal control entered value display")
	}
}
