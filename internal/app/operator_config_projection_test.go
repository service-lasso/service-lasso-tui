package app

import (
	"encoding/json"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func projectionForm() api.OperatorConfigForm {
	ready := api.OperatorAvailability{Supported: true, Available: true}
	return api.OperatorConfigForm{ServiceID: "service", DefinitionRevision: "definition", ModelEpoch: "epoch", Availability: ready, Catalogs: []api.OperatorCatalog{}, Fields: []api.OperatorField{
		{Selector: "enabled", Type: "boolean", Value: json.RawMessage(`false`), Constraints: json.RawMessage(`{}`), Availability: ready},
		{Selector: "autostart", Type: "boolean", Value: json.RawMessage(`false`), Constraints: json.RawMessage(`{}`), Availability: ready},
	}}
}
func TestConfigProjectionRoundTripAndFieldDraftParity(t *testing.T) {
	form := projectionForm()
	document, err := configProjectionYAML(form)
	if err != nil {
		t.Fatal(err)
	}
	operations, err := configProjectionOperations(form, document)
	if err != nil || len(operations) != 0 {
		t.Fatalf("unchanged: %v", err)
	}
	document = []byte(strings.Replace(string(document), "enabled: false", "enabled: true", 1))
	operations, err = configProjectionOperations(form, document)
	if err != nil || len(operations) != 1 {
		t.Fatalf("edited: %v", err)
	}
	model := operatorModel{config: &form, draft: operatorDraft{Action: "config_patch", Expected: "definition", Fields: form.Fields[:1], Selector: "enabled", Text: "true", Values: map[string][]byte{}}}
	if !model.stageConfigField() {
		t.Fatal("old field flow rejected")
	}
	old, _ := json.Marshal(model.draft.ConfigOperations)
	edited, _ := json.Marshal(operations)
	if string(old) != string(edited) {
		t.Fatalf("draft mismatch: %s / %s", old, edited)
	}
}
func TestConfigProjectionRejectsInvalidAndForeignYAML(t *testing.T) {
	form := projectionForm()
	for _, document := range []string{"enabled: [", "enabled: true\nautostart: false\nprivate: secret\n", "enabled: true\nenabled: false\n", "enabled: 1\nautostart: false\n", "enabled: true\n", "enabled: &value true\nautostart: *value\n", "enabled: true\nautostart: false\n---\nenabled: false\n"} {
		if _, err := configProjectionOperations(form, []byte(document)); err == nil {
			t.Fatalf("accepted invalid YAML %q", document)
		}
	}
}
func TestConfigProjectionExcludesUnadmittedContent(t *testing.T) {
	form := projectionForm()
	form.Fields = append(form.Fields, api.OperatorField{Selector: "config.files[0]", Type: "file_entry", Value: json.RawMessage(`{"content":"private content"}`)}, api.OperatorField{Selector: "private.token", Type: "string", Value: json.RawMessage(`"private token"`)})
	document, err := configProjectionYAML(form)
	if err != nil || strings.Contains(string(document), "private") {
		t.Fatal("projection exposed non-scalar or unadmitted data")
	}
}

func TestConfigProjectionOptionalNullAndRequiredNull(t *testing.T) {
	form := projectionForm()
	form.Fields[0].Value = json.RawMessage(`null`)
	document, err := configProjectionYAML(form)
	if err != nil || !strings.Contains(string(document), "enabled: null") {
		t.Fatalf("unset omitted: %s %v", document, err)
	}
	operations, err := configProjectionOperations(form, []byte("enabled: true\nautostart: false\n"))
	if err != nil || len(operations) != 1 || operations[0].Op != "set" {
		t.Fatalf("unset to set: %#v %v", operations, err)
	}
	form = projectionForm()
	operations, err = configProjectionOperations(form, []byte("enabled: null\nautostart: false\n"))
	if err != nil || len(operations) != 1 || operations[0].Op != "unset" || operations[0].Value != nil {
		t.Fatalf("set to unset: %#v %v", operations, err)
	}
	if _, err = configProjectionOperations(form, []byte("autostart: false\n")); err == nil {
		t.Fatal("missing accepted as explicit null")
	}
	form.Fields[0] = api.OperatorField{Selector: "updates.installWindow.start", Type: "string", Value: json.RawMessage(`"12:00"`), Constraints: json.RawMessage(`{}`), Availability: form.Availability}
	if _, err = configProjectionOperations(form, []byte("updates.installWindow.start: null\nautostart: false\n")); err == nil {
		t.Fatal("required field null accepted")
	}
}

func TestConfigProjectionPreservesIntegerTypeAndSafeBoundaries(t *testing.T) {
	for _, raw := range []string{"3", "9007199254740991", "-9007199254740991", "1000000000000000", "1e3"} {
		t.Run(raw, func(t *testing.T) {
			form := projectionForm()
			form.Fields[0] = api.OperatorField{Selector: "serviceorder", Type: "integer", Value: json.RawMessage(raw), Constraints: json.RawMessage(`{}`), Availability: form.Availability}
			document, err := configProjectionYAML(form)
			if err != nil {
				t.Fatal(err)
			}
			operations, err := configProjectionOperations(form, document)
			if err != nil || len(operations) != 0 {
				t.Fatalf("integer roundtrip changed/refused %s: %s %v", raw, document, err)
			}
		})
	}
}
