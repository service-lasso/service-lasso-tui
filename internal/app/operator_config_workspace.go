package app

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type configWorkspace struct {
	Selection            operatorPageSelection
	Revision, ModelEpoch string
	Operations           []api.OperatorConfigOperation
}

func (m operatorModel) configWorkspaceCurrent() bool {
	return m.configWorkspace != nil && m.config != nil && m.configWorkspace.Selection == m.pageSelection() && m.configWorkspace.Revision == m.config.DefinitionRevision && m.configWorkspace.ModelEpoch == m.config.ModelEpoch
}
func (m operatorModel) stagedConfigOperations() []api.OperatorConfigOperation {
	if m.configWorkspaceCurrent() {
		return m.configWorkspace.Operations
	}
	return nil
}
func (m *operatorModel) retainConfigOperations(operations []api.OperatorConfigOperation) {
	m.configWorkspace = &configWorkspace{m.pageSelection(), m.config.DefinitionRevision, m.config.ModelEpoch, append([]api.OperatorConfigOperation(nil), operations...)}
}
func (m operatorModel) newConfigDraft() operatorDraft {
	return operatorDraft{ReadConnection: m.epoch, ReadSelection: m.selection, Service: m.service, ReadService: m.service, ReadJourney: m.journey, ReadFilter: m.filter(), Context: m.binding, Dirty: true, Values: map[string][]byte{}, Action: "config_patch", Definition: m.config.DefinitionRevision, Expected: m.config.DefinitionRevision, ConfigModelEpoch: m.config.ModelEpoch, ConfigOriginal: configOriginalFields(*m.config), ConfigOperations: append([]api.OperatorConfigOperation(nil), m.stagedConfigOperations()...)}
}
func (m *operatorModel) stageConfigAndReturn() tea.Cmd {
	if m.loading || m.draft.Preview != nil || m.draft.Sent || !m.draftSelectionCurrent() || !m.stageConfigField() {
		return nil
	}
	m.retainConfigOperations(m.draft.ConfigOperations)
	m.draft = operatorDraft{}
	m.navigationTaskOpen = false
	m.navigationTaskOrigin = nil
	return nil
}
func (m *operatorModel) reviewConfigChanges() tea.Cmd {
	if m.navigationLevel() == 3 {
		if m.draft.Action == "config_patch" && m.draft.Preview == nil {
			return m.previewDraft()
		}
		return nil
	}
	if !m.canStartConfigWorkspace() || len(m.stagedConfigOperations()) == 0 {
		return nil
	}
	m.draft = m.newConfigDraft()
	m.navigationTaskOpen = true
	return m.previewDraft()
}
func (m *operatorModel) beginConfigExternal() tea.Cmd {
	if !m.canStartConfigWorkspace() || len(configProjectionFields(*m.config)) == 0 {
		return nil
	}
	editor := os.Getenv("EDITOR")
	if strings.TrimSpace(editor) == "" {
		m.errorText = "Set EDITOR to an editor executable to edit the admitted YAML projection."
		return nil
	}
	ticket := m.ticket()
	command, err := configExternalCommand(*m.config, editor, configExternalOptions{Ticket: &ticket, Operations: m.stagedConfigOperations()})
	if err != nil {
		m.errorText = err.Error()
		return nil
	}
	m.configExternal = &ticket
	m.navigationTaskOpen = true
	return command
}
func (m *operatorModel) acceptConfigExternal(result configExternalResult) tea.Cmd {
	owner := m.configExternal
	if owner == nil || result.Owner == nil || *owner != *result.Owner {
		return nil
	}
	m.configExternal = nil
	m.navigationTaskOpen = false
	if m.observationDisplayBlocked() || m.formReadFailed() {
		return nil
	}
	if owner == nil || result.Owner == nil || *owner != *result.Owner || !m.current(*owner) || m.config == nil || result.Form.ServiceID != m.service || result.Form.DefinitionRevision != m.config.DefinitionRevision || result.Form.ModelEpoch != m.config.ModelEpoch {
		m.errorText = "Configuration editor result is stale; refresh and edit again."
		return nil
	}
	if result.Err != nil {
		m.errorText = result.Err.Error()
		return nil
	}
	operations := []api.OperatorConfigOperation{}
	projected := configProjectionFields(*m.config)
	for _, operation := range m.stagedConfigOperations() {
		if _, included := projected[operation.Selector]; !included {
			operations = append(operations, operation)
		}
	}
	operations = append(operations, result.Operations...)
	if len(operations) == 0 {
		m.configWorkspace = nil
		m.warning = "Editor returned no configuration changes."
		return nil
	}
	if !m.config.ValidateOperations(operations) {
		m.errorText = "Editor changes conflict with the current admitted configuration."
		return nil
	}
	raw, err := json.Marshal(struct {
		ExpectedRevision string                        `json:"expectedRevision"`
		Operations       []api.OperatorConfigOperation `json:"operations"`
	}{m.config.DefinitionRevision, operations})
	if err != nil || len(raw) > api.OperatorRequestBytes {
		m.errorText = "The combined configuration changes exceed the request byte limit."
		return nil
	}
	m.retainConfigOperations(operations)
	m.draft = m.newConfigDraft()
	m.navigationTaskOpen = true
	return m.previewDraft()
}
func (m operatorModel) useConfigTreeView() bool {
	return m.journey == "config" && m.configTab == 0 && m.navigationLevel() == 2 && m.config != nil && m.pageSelectionCurrent() && !m.formReadFailed() && !m.observationDisplayBlocked() && !m.loading && m.errorText == "" && m.warning == "" && m.operation == nil
}
func (m operatorModel) operatorConfigTreeView() string {
	width := max(20, m.width-4)
	lines := []string{m.operatorConnectionHeader(width)}
	lines = append(lines, m.styledServiceChrome(width)...)
	footers := m.footerLines(width)
	height := max(3, m.height-len(lines)-len(footers))
	rows := configTreeRows(*m.config, m.stagedConfigOperations())
	cells := [][]string{}
	for _, row := range rows {
		state := ""
		if row.FieldIndex < len(m.config.Fields) {
			state = operatorReason(m.config.Fields[row.FieldIndex].Availability)
			if m.config.Fields[row.FieldIndex].Readonly {
				state = "read-only"
			}
		} else {
			catalog := m.config.Catalogs[row.FieldIndex-len(m.config.Fields)]
			state = operatorReason(catalog.Availability)
			if catalog.Readonly {
				state = "read-only"
			}
		}
		cells = append(cells, []string{row.Modified, row.Label, row.Value, row.Type, state})
	}
	tableWidth := width
	if width >= 116 {
		tableWidth = width * 2 / 3
	}
	name := max(12, (tableWidth-6)*2/5)
	value := max(8, tableWidth-6-name-23)
	inspector := []string{"FIELD CONSTRAINTS"}
	if m.row >= 0 && m.row < len(m.config.Fields) {
		inspector = append(inspector, configFieldInspector(m.config.Fields[m.row])...)
		if width < 116 {
			inspector = compactConfigFieldInspector(m.config.Fields[m.row])
		}
	} else {
		inspector = append(inspector, "Collection editor uses Core-issued handles.")
	}
	tableHeight := height - 1
	if width < 116 {
		tableHeight = max(3, height-len(inspector)-1)
	}
	table := ui.Table{Columns: []ui.Column{{Name: "*", Width: 1}, {Name: "NAME / CONFIG TREE", Width: name}, {Name: "VALUE", Width: value}, {Name: "TYPE", Width: 10}, {Name: "STATE", Width: 12}}, Rows: cells, Selected: m.row, Offset: m.scroll, Width: tableWidth, Height: tableHeight, Theme: operatorUITheme()}
	body := table.Render()
	if width >= 116 {
		left := body
		body = nil
		rightWidth := max(1, width-tableWidth-3)
		for i := 0; i < max(len(left), len(inspector)); i++ {
			a, b := "", ""
			if i < len(left) {
				a = left[i]
			}
			if i < len(inspector) {
				b = inspector[i]
			}
			body = append(body, ui.Fit(a, tableWidth)+" │ "+ui.Fit(b, rightWidth))
		}
	} else {
		body = append(body, inspector...)
	}
	body = append(body, fmt.Sprintf("%d staged changes · * marks pending edits", len(m.stagedConfigOperations())))
	lines = append(lines, body...)
	lines = append(lines, footers...)
	return m.composeReadScreen(lines, len(m.serviceSectionRows(width)), len(footers))
}

func configOriginalFields(form api.OperatorConfigForm) []api.OperatorField {
	fields := make([]api.OperatorField, 0, len(form.Fields))
	for _, field := range form.Fields {
		original := api.OperatorField{Selector: field.Selector, Type: field.Type}
		switch field.Type {
		case "boolean", "integer", "string", "enum", "string_array":
			original.Value = append([]byte(nil), field.Value...)
		}
		fields = append(fields, original)
	}
	return fields
}

func (m operatorModel) canStartConfigWorkspace() bool {
	return m.journey == "config" && m.configTab == 0 && m.config != nil && m.config.ServiceID == m.service && m.config.Availability.Available && m.pageSelectionCurrent() && !m.formReadFailed() && !m.observationDisplayBlocked() && !m.mutationBlocked() && !m.draft.Sent && !m.loading && m.discovery != nil && m.binding.Valid() && (m.operation == nil || m.operation.Operation.CanClear())
}
func (m operatorModel) hasStagedConfig() bool {
	return m.configWorkspace != nil && len(m.configWorkspace.Operations) > 0 && m.configWorkspace.Selection.Epoch == m.epoch && m.configWorkspace.Selection.Binding == m.binding
}
