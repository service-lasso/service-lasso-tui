package app

import (
	"bytes"
	"encoding/json"
	"errors"
	"io"
	"reflect"
	"sort"

	"github.com/service-lasso/service-lasso-tui/internal/api"
	"gopkg.in/yaml.v3"
)

var errConfigProjection = errors.New("Editor YAML must contain exactly the admitted editable scalar fields and satisfy their constraints.")

// The editor receives only Core-admitted scalar values. Collection content and
// runtime definitions must never enter the local projection.
func configProjectionFields(form api.OperatorConfigForm) map[string]api.OperatorField {
	fields := map[string]api.OperatorField{}
	for _, field := range form.Fields {
		switch field.Type {
		case "boolean", "integer", "string", "enum", "string_array":
			if api.OperatorEditableValue(field, field.Value) || form.ValidateOperations([]api.OperatorConfigOperation{{Op: "unset", Selector: field.Selector}}) {
				fields[field.Selector] = field
			}
		}
	}
	return fields
}
func configProjectionYAML(form api.OperatorConfigForm) ([]byte, error) {
	fields := configProjectionFields(form)
	values := map[string]any{}
	for selector, field := range fields {
		var value any
		if json.Unmarshal(field.Value, &value) != nil {
			return nil, errConfigProjection
		}
		values[selector] = value
	}
	return yaml.Marshal(values)
}
func configProjectionOperations(form api.OperatorConfigForm, document []byte) ([]api.OperatorConfigOperation, error) {
	if len(document) > api.OperatorRequestBytes {
		return nil, errConfigProjection
	}
	decoder := yaml.NewDecoder(bytes.NewReader(document))
	var node yaml.Node
	if decoder.Decode(&node) != nil || len(node.Content) != 1 || node.Content[0].Kind != yaml.MappingNode {
		return nil, errConfigProjection
	}
	var trailing yaml.Node
	if decoder.Decode(&trailing) != io.EOF {
		return nil, errConfigProjection
	}
	fields := configProjectionFields(form)
	mapping := node.Content[0]
	if len(mapping.Content) != 2*len(fields) {
		return nil, errConfigProjection
	}
	seen := map[string]bool{}
	values := map[string]json.RawMessage{}
	for i := 0; i < len(mapping.Content); i += 2 {
		key, value := mapping.Content[i], mapping.Content[i+1]
		field, ok := fields[key.Value]
		if key.Kind != yaml.ScalarNode || key.Tag != "!!str" || !ok || seen[key.Value] || !configProjectionNode(value) {
			return nil, errConfigProjection
		}
		seen[key.Value] = true
		var decoded any
		if value.Decode(&decoded) != nil {
			return nil, errConfigProjection
		}
		raw, err := json.Marshal(decoded)
		if err != nil || (string(raw) != "null" && !api.OperatorEditableValue(field, raw)) || (string(raw) == "null" && !form.ValidateOperations([]api.OperatorConfigOperation{{Op: "unset", Selector: field.Selector}})) {
			return nil, errConfigProjection
		}
		values[key.Value] = raw
	}
	selectors := make([]string, 0, len(fields))
	for selector := range fields {
		selectors = append(selectors, selector)
	}
	sort.Strings(selectors)
	var operations []api.OperatorConfigOperation
	for _, selector := range selectors {
		var old, new any
		json.Unmarshal(fields[selector].Value, &old)
		json.Unmarshal(values[selector], &new)
		if !reflect.DeepEqual(old, new) {
			if new == nil {
				operations = append(operations, api.OperatorConfigOperation{Op: "unset", Selector: selector})
			} else {
				operations = append(operations, api.OperatorConfigOperation{Op: "set", Selector: selector, Value: values[selector]})
			}
		}
	}
	if len(operations) > 0 && !form.ValidateOperations(operations) {
		return nil, errConfigProjection
	}
	return operations, nil
}
func configProjectionNode(node *yaml.Node) bool {
	if node.Anchor != "" || node.Alias != nil {
		return false
	}
	if node.Kind == yaml.ScalarNode {
		return node.Tag == "!!str" || node.Tag == "!!int" || node.Tag == "!!bool" || node.Tag == "!!null"
	}
	if node.Kind != yaml.SequenceNode {
		return false
	}
	for _, child := range node.Content {
		if child.Kind != yaml.ScalarNode || child.Tag != "!!str" || !configProjectionNode(child) {
			return false
		}
	}
	return true
}
