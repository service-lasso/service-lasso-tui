package app

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func intervalConfigFixture(t *testing.T, width, height int) operatorModel {
	model := configWorkspaceFixture(t)
	model.width, model.height = width, height
	model.row = 0
	model.config.Fields[0] = api.OperatorField{Selector: "monitoring.intervalSeconds", Type: "integer", Value: json.RawMessage(`30`), Constraints: json.RawMessage(`{"minimum":5,"maximum":3600}`), Availability: model.config.Availability}
	return model
}
func TestConfigMinimumWidthInspectorKeepsTypeDefaultAndBothBounds(t *testing.T) {
	model := intervalConfigFixture(t, 80, 24)
	visible := ansi.Strip(model.View())
	for _, required := range []string{"Type: integer", "Default: unknown", "Range: 5..3600"} {
		if !strings.Contains(visible, required) {
			t.Fatalf("compact inspector omitted %s\n%s", required, visible)
		}
	}
	if strings.Contains(visible, "Alt+Enter stage") {
		t.Fatal("L2 advertised an L3-only stage gesture")
	}
}
func TestConfigWideInspectorIsBesideTheTree(t *testing.T) {
	model := intervalConfigFixture(t, 120, 36)
	visible := ansi.Strip(model.View())
	beside := false
	for _, line := range strings.Split(visible, "\n") {
		if strings.Contains(line, "NAME / CONFIG TREE") && strings.Contains(line, "FIELD CONSTRAINTS") {
			beside = true
		}
	}
	if !beside {
		t.Fatal("wide inspector was stacked below the tree instead of beside it")
	}
}
func TestConfigCompactReviewHasNoOrphanedReadOnlyColumns(t *testing.T) {
	model := intervalConfigFixture(t, 80, 24)
	model.retainConfigOperations([]api.OperatorConfigOperation{{Op: "set", Selector: "monitoring.intervalSeconds", Value: json.RawMessage(`15`)}})
	model.draft = model.newConfigDraft()
	expires := "2099-12-15T02:00:00.000Z"
	id := "confirmation"
	phrase := "confirm config-patch " + strings.Repeat("a", 32)
	model.draft.Preview = &api.OperatorPreview{PlanID: "plan", ServiceID: "root", ActionID: "config_patch", DefinitionRevision: "definition", ExpectedRevision: "definition", Generation: "generation", ModelEpoch: "epoch", Availability: model.config.Availability, Targets: []string{"root"}, Effects: []string{"materialize_config"}, ExpiresAt: expires, Confirmation: api.OperatorConfirmation{Required: true, ID: &id, PhraseKey: &phrase, ExpiresAt: &expires}}
	visible := ansi.Strip(model.View())
	if strings.Contains(visible, "CONFIG TREE") || strings.Contains(visible, "NAME") {
		t.Fatal("read-only columns leaked into actionable compact review")
	}
	for _, required := range []string{"monitoring.intervalSeconds", "- 30", "+ 15", "Original preview targets:", "Original effects:", "materialize_config", "Confirmation phrase:", phrase, "Confirmation expires:", "Preview expires:", "Enter confirm"} {
		if !strings.Contains(visible, required) {
			t.Fatalf("compact review omitted %s\n%s", required, visible)
		}
	}
}
