package app

import (
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func operatorConfigValue(field api.OperatorField) string {
	switch field.Type {
	case "boolean", "integer", "string", "enum", "string_array":
		if len(field.Value) == 0 {
			return " = unknown"
		}
		return " = " + ansi.Truncate(operatorText(string(field.Value)), 64, "…")
	default:
		return ""
	}
}
