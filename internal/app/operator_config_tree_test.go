package app

import (
	"encoding/json"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"strings"
	"testing"
)

func TestConfigTreeModifiedValueConstraintsAndDiff(t *testing.T) {
	form := projectionForm()
	form.Fields[0].Selector = "monitoring.enabled"
	operations := []api.OperatorConfigOperation{{Op: "set", Selector: "monitoring.enabled", Value: json.RawMessage(`true`)}}
	rows := configTreeRows(form, operations)
	if rows[0].Label != "monitoring ▸ enabled" || rows[0].Value != "true" || rows[0].Modified != "*" || rows[0].FieldIndex != 0 {
		t.Fatalf("%#v", rows[0])
	}
	inspector := strings.Join(configFieldInspector(form.Fields[0]), "\n")
	if !strings.Contains(inspector, "Default: unknown") {
		t.Fatal(inspector)
	}
	diff := strings.Join(configOperationDiff(form, operations), "\n")
	if !strings.Contains(diff, "- false\n+ true") {
		t.Fatal(diff)
	}
}
