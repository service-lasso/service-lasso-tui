package app

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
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
	return m.journey == "config" && m.configTab == 0 && m.navigationLevel() == 2 && m.config != nil && m.pageSelectionCurrent() && !m.formReadFailed() && !m.observationDisplayBlocked() && !m.loading && m.errorText == "" && m.warning == "" && m.custodyWarning == "" && m.terminalRefreshWarning == "" && len(m.fieldErrors) == 0 && m.operation == nil
}
func (m operatorModel) operatorConfigTreeView() string {
	width := m.serviceContentWidth()
	height := max(3, m.serviceContentHeight())
	remainingHeight := max(2, height-2)
	rows := configTreeRows(*m.config, m.stagedConfigOperations())
	cells := configTreeCells(*m.config, rows)
	tableWidth := width
	if width >= 96 {
		tableWidth = width * 2 / 3
	}
	inspectorPlain := []string{"FIELD CONSTRAINTS"}
	if m.row >= 0 && m.row < len(m.config.Fields) {
		if width < 116 {
			inspectorPlain = compactConfigFieldInspector(m.config.Fields[m.row])
		} else {
			inspectorPlain = append(inspectorPlain, configFieldInspector(m.config.Fields[m.row])...)
		}
	} else {
		inspectorPlain = append(inspectorPlain, "Collection editor uses Core-issued handles.")
	}
	inspector := make([]string, len(inspectorPlain))
	for i, line := range inspectorPlain {
		if strings.HasPrefix(line, "FIELD CONSTRAINTS") {
			inspector[i] = serviceAccentHeading(line)
			continue
		}
		inspector[i] = styleServiceColonLine(line)
	}
	tableHeight := remainingHeight - 1
	if width < 96 {
		tableHeight = max(3, remainingHeight-len(inspector)-1)
	}
	left := configTableLines(cells, m.row, m.scroll, tableHeight, tableWidth)
	body := []string{serviceHeading("Config"), ""}
	if width >= 96 {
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
		body = append(body, left...)
		body = append(body, inspector...)
	}
	body = append(body, serviceDim(fmt.Sprintf("%d staged changes · * marks pending edits", len(m.stagedConfigOperations()))))
	return m.renderServiceContent(body)
}

func configTableMiddleEllipsize(text string, width int) string {
	if width <= 0 {
		return ""
	}
	text = operatorText(text)
	if ansi.StringWidth(text) <= width {
		return text
	}
	if width == 1 {
		return "…"
	}
	budget := width - 1
	leftBudget := budget / 2
	rightBudget := budget - leftBudget
	total := ansi.StringWidth(text)
	left := ansi.Truncate(text, leftBudget, "")
	right := ""
	if rightBudget > 0 {
		right = ansi.TruncateLeft(text, max(0, total-rightBudget), "")
	}
	out := left + "…" + right
	if ansi.StringWidth(out) > width {
		out = ansi.Truncate(out, width, "…")
	}
	return out
}

func configTreeCells(form api.OperatorConfigForm, rows []configTreeRow) [][]string {
	cells := [][]string{}
	for _, row := range rows {
		state := ""
		if row.FieldIndex < len(form.Fields) {
			state = operatorReason(form.Fields[row.FieldIndex].Availability)
			if form.Fields[row.FieldIndex].Readonly {
				state = "read-only"
			}
		} else if index := row.FieldIndex - len(form.Fields); index >= 0 && index < len(form.Catalogs) {
			catalog := form.Catalogs[index]
			state = operatorReason(catalog.Availability)
			if catalog.Readonly {
				state = "read-only"
			}
		}
		cells = append(cells, []string{row.Modified, row.Label, row.Value, row.Type, state})
	}
	return cells
}

func (m operatorModel) serviceConfigEditorTable(width int) []string {
	if m.config == nil {
		return nil
	}
	rows := configTreeRows(*m.config, m.stagedConfigOperations())
	cells := configTreeCells(*m.config, rows)
	height := max(3, m.serviceContentHeight()-8)
	if height < len(cells)+1 {
		height = len(cells) + 1
	}
	return configTableLines(cells, m.row, 0, height, width)
}

func configTableLines(cells [][]string, selected, offset, height, width int) []string {
	type configColumn struct {
		cell, header string
		min, width   int
	}
	headers := []string{"*", "NAME / CONFIG TREE", "VALUE", "TYPE", "STATE"}
	minimums := []int{1, 8, 5, 4, 5}
	columns := make([]configColumn, 0, len(headers))
	for i, header := range headers {
		natural := ansi.StringWidth(header)
		for _, row := range cells {
			if i < len(row) {
				natural = max(natural, ansi.StringWidth(operatorText(row[i])))
			}
		}
		columns = append(columns, configColumn{cell: header, header: header, min: minimums[i], width: natural})
	}
	const separator = "  "
	budget := func() int {
		return width - 2 - len(separator)*max(0, len(columns)-1)
	}
	sum := func() int {
		total := 0
		for _, column := range columns {
			total += column.width
		}
		return total
	}
	shrink := func(index, floor int) {
		if index < 0 || index >= len(columns) {
			return
		}
		excess := sum() - budget()
		if excess <= 0 || columns[index].width <= floor {
			return
		}
		columns[index].width -= min(excess, columns[index].width-floor)
	}
	dropType := func() {
		if sum() <= budget() {
			return
		}
		for i := range columns {
			if columns[i].cell == "TYPE" {
				columns = append(columns[:i], columns[i+1:]...)
				return
			}
		}
	}
	// Keep one row per field. Prefer shortening NAME with a middle ellipsis so
	// TYPE/STATE stay readable, then narrow optional columns only if needed.
	typeIndex := func() int {
		for i := range columns {
			if columns[i].cell == "TYPE" {
				return i
			}
		}
		return -1
	}
	stateIndex := func() int {
		for i := range columns {
			if columns[i].cell == "STATE" {
				return i
			}
		}
		return -1
	}
	valueIndex := func() int {
		for i := range columns {
			if columns[i].cell == "VALUE" {
				return i
			}
		}
		return -1
	}
	// Narrow optional cells before shortening the field path so long selectors
	// stay readable on one row at the minimum viewport.
	if i := valueIndex(); i >= 0 {
		shrink(i, columns[i].min)
	}
	if i := typeIndex(); i >= 0 {
		shrink(i, columns[i].min)
	}
	if sum() > budget() {
		dropType()
	}
	if i := stateIndex(); i >= 0 {
		shrink(i, columns[i].min)
	}
	if excess := sum() - budget(); excess > 0 {
		if nameIndex := 1; nameIndex < len(columns) {
			columns[nameIndex].width = max(1, columns[nameIndex].width-excess)
		}
	}
	formatCell := func(column configColumn, value string) string {
		cellWidth := max(1, column.width)
		if column.cell == "NAME / CONFIG TREE" {
			return padServiceCell(configTableMiddleEllipsize(value, cellWidth), cellWidth)
		}
		if ansi.StringWidth(operatorText(value)) > cellWidth {
			value = ansi.Truncate(operatorText(value), cellWidth, "…")
		} else {
			value = operatorText(value)
		}
		return padServiceCell(value, cellWidth)
	}
	formatRow := func(marker string, values []string, isSelected bool) string {
		pieces := make([]string, len(columns))
		for i, column := range columns {
			value := ""
			if columnIndex := mapColumnCell(column.cell); columnIndex >= 0 && columnIndex < len(values) {
				value = values[columnIndex]
			}
			pieces[i] = formatCell(column, value)
		}
		line := marker + strings.Join(pieces, separator)
		if ansi.StringWidth(line) > width {
			line = ansi.Truncate(line, width, "")
		}
		if isSelected {
			line = operatorRender(operatorFocusStyle, line)
		}
		return line
	}
	headerPieces := make([]string, len(columns))
	for i, column := range columns {
		headerPieces[i] = formatCell(column, column.header)
	}
	header := serviceAccentHeading("  " + strings.Join(headerPieces, separator))
	out := []string{header}
	start := max(0, min(offset, len(cells)))
	if selected >= 0 && selected < start {
		start = selected
	}
	for rendered := 0; start < len(cells) && rendered < height; start++ {
		marker := "  "
		if start == selected {
			marker = "> "
		}
		line := formatRow(marker, cells[start], start == selected)
		out = append(out, line)
		rendered++
	}
	if len(cells) == 0 {
		out = append(out, serviceDim("No configuration fields reported."))
	}
	return out
}

func mapColumnCell(header string) int {
	switch header {
	case "*":
		return 0
	case "NAME / CONFIG TREE":
		return 1
	case "VALUE":
		return 2
	case "TYPE":
		return 3
	case "STATE":
		return 4
	}
	return -1
}

func styleServiceColonLine(line string) string {
	if line == "" {
		return line
	}
	if strings.Contains(line, "\x1b") {
		return line
	}
	parts := strings.Split(line, " · ")
	styled := make([]string, 0, len(parts))
	for _, part := range parts {
		if idx := strings.Index(part, ": "); idx > 0 {
			label := part[:idx+1]
			value := part[idx+2:]
			if value == "—" {
				styled = append(styled, serviceDim(label+" "+value))
			} else {
				styled = append(styled, serviceDim(label)+" "+serviceNormal(value))
			}
			continue
		}
		styled = append(styled, serviceNormal(part))
	}
	return strings.Join(styled, serviceDim(" · "))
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
