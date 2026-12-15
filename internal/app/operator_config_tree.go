package app

import (
	"encoding/json"
	"fmt"
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type configTreeRow struct {
	Selector, Label, Value, Type, Modified string
	FieldIndex                             int
}

func configTreeRows(form api.OperatorConfigForm, operations []api.OperatorConfigOperation) []configTreeRow {
	staged := map[string]api.OperatorConfigOperation{}
	for _, operation := range operations {
		staged[operation.Selector] = operation
	}
	rows := make([]configTreeRow, 0, len(form.Fields)+len(form.Catalogs))
	for i, field := range form.Fields {
		value := strings.TrimPrefix(operatorConfigValue(field), " = ")
		modified := ""
		if operation, ok := staged[field.Selector]; ok {
			modified = "*"
			if operation.Op == "set" {
				copy := field
				copy.Value = operation.Value
				value = strings.TrimPrefix(operatorConfigValue(copy), " = ")
			} else if operation.Op == "unset" {
				value = "(unset)"
			}
		}
		parts := strings.Split(field.Selector, ".")
		label := strings.Join(parts, " ▸ ")
		rows = append(rows, configTreeRow{field.Selector, label, value, field.Type, modified, i})
	}
	for i, catalog := range form.Catalogs {
		modified := ""
		if _, ok := staged[catalog.Selector]; ok {
			modified = "*"
		}
		rows = append(rows, configTreeRow{catalog.Selector, strings.ReplaceAll(catalog.Selector, ".", " ▸ "), fmt.Sprintf("%d entries", len(catalog.Entries)), catalog.Type, modified, len(form.Fields) + i})
	}
	return rows
}
func configFieldInspector(field api.OperatorField) []string {
	rows := []string{operatorText(field.Selector), "Type: " + field.Type, "Default: unknown (not reported)"}
	var constraints map[string]json.RawMessage
	if json.Unmarshal(field.Constraints, &constraints) == nil {
		if value, ok := constraints["default"]; ok {
			rows[2] = "Default: " + operatorText(string(value))
		}
		for _, key := range []string{"minimum", "maximum", "min", "max", "minLength", "maxLength", "pattern", "values", "maxItems"} {
			if value, ok := constraints[key]; ok {
				rows = append(rows, key+": "+operatorText(string(value)))
			}
		}
	}
	rows = append(rows, "Availability: "+operatorReason(field.Availability))
	if field.Readonly {
		rows = append(rows, "Read only")
	}
	return rows
}
func configOperationDiff(form api.OperatorConfigForm, operations []api.OperatorConfigOperation) []string {
	fields := map[string]api.OperatorField{}
	for _, field := range form.Fields {
		fields[field.Selector] = field
	}
	rows := []string{}
	for _, operation := range operations {
		field, ok := fields[operation.Selector]
		if ok && (operation.Op == "set" || operation.Op == "unset") {
			old := strings.TrimPrefix(operatorConfigValue(field), " = ")
			updated := "(unset)"
			if operation.Op == "set" {
				field.Value = operation.Value
				updated = strings.TrimPrefix(operatorConfigValue(field), " = ")
			}
			if old == "" {
				old = "[collection entry]"
			}
			if updated == "" {
				updated = "[collection entry]"
			}
			rows = append(rows, operatorText(operation.Selector), "- "+old, "+ "+updated)
		} else {
			rows = append(rows, operatorText(operation.Selector)+": "+operation.Op+" [admitted collection change]")
		}
	}
	return rows
}

// Compact inspector keeps type, default and both bounds together at the minimum
// viewport. The selected tree row already carries value and availability.
func compactConfigFieldInspector(field api.OperatorField) []string {
	details := configFieldInspector(field)
	heading := "FIELD CONSTRAINTS · " + details[0]
	if field.Readonly {
		heading += " · read-only"
	}
	rows := []string{heading, details[1] + " · " + details[2]}
	var constraints map[string]json.RawMessage
	json.Unmarshal(field.Constraints, &constraints)
	bound := func(keys ...string) string {
		for _, key := range keys {
			if value, ok := constraints[key]; ok {
				return operatorText(string(value))
			}
		}
		return "not supplied"
	}
	minimum, maximum := bound("minimum", "min"), bound("maximum", "max")
	switch {
	case minimum != "not supplied" || maximum != "not supplied":
		rows = append(rows, "Range: "+minimum+".."+maximum)
	case constraints["minLength"] != nil || constraints["maxLength"] != nil:
		rows = append(rows, "Length: "+bound("minLength")+".."+bound("maxLength"))
	case constraints["values"] != nil:
		rows = append(rows, "Values: "+operatorText(string(constraints["values"])))
	case constraints["pattern"] != nil:
		rows = append(rows, "Pattern: "+operatorText(string(constraints["pattern"])))
	default:
		rows = append(rows, "Range: not supplied by Core")
	}
	return rows
}
