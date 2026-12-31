package app

import (
	"net/url"
	"strings"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

const (
	serviceContentInsetLeft  = 2
	serviceContentInsetRight = 1
)

func (m operatorModel) serviceContentPaneWidth() int {
	if m.width <= 0 {
		return 1
	}
	return max(1, m.width-l1RailWidthFor(m.width)-3)
}

func (m operatorModel) serviceContentWidth() int {
	return max(1, m.serviceContentPaneWidth()-serviceContentInsetLeft-serviceContentInsetRight)
}

func (m operatorModel) serviceTaskFrameActive() bool {
	return m.service != "" && m.navigationLevel() == 3 && m.width >= 40 && m.height >= 4
}

func (m operatorModel) serviceFrameActive() bool {
	return m.service != "" && (m.navigationLevel() == 2 || m.serviceTaskFrameActive())
}

func (m operatorModel) serviceFooterLineCount(width int) int {
	return 1
}

func (m operatorModel) serviceContentHeight() int {
	if m.height <= 0 {
		return 1
	}
	return max(1, m.height-3-m.serviceFooterLineCount(m.width))
}

type operatorServiceFrameObservation struct {
	Valid     bool
	Epoch     uint64
	Binding   api.OperatorContext
	ServiceID string
	Summary   api.OperatorService
}

func (m operatorModel) admittedServiceDetailSummary() (api.OperatorService, bool) {
	if m.service == "" || m.detail == nil || m.detail.Summary.ServiceID != m.service {
		return api.OperatorService{}, false
	}
	detail, detailAdmitted := m.pageSelections["detail"]
	failed, failedDetail := m.failedFormSelections["detail"]
	if !detailAdmitted || detail.Epoch != m.epoch || detail.Binding != m.binding || detail.Service != m.service || (failedDetail && failed == detail) {
		return api.OperatorService{}, false
	}
	return m.detail.Summary, true
}

func (m operatorModel) admittedOverviewServiceSummary() (api.OperatorService, bool) {
	if m.service == "" {
		return api.OperatorService{}, false
	}
	overview, admitted := m.pageSelections["overview"]
	if !admitted || overview.Epoch != m.epoch || overview.Binding != m.binding || m.services.Snapshot == "" || m.services.Stale || operatorSnapshotExpired(m.services.Expiry, time.Now()) {
		return api.OperatorService{}, false
	}
	for _, row := range m.services.Rows {
		if row.ServiceID == m.service {
			return row, true
		}
	}
	return api.OperatorService{}, false
}

func (m *operatorModel) retainServiceFrameSummary(summary api.OperatorService) {
	if m.service == "" || summary.ServiceID != m.service {
		return
	}
	m.serviceFrameRetained = operatorServiceFrameObservation{Valid: true, Epoch: m.epoch, Binding: m.binding, ServiceID: m.service, Summary: summary}
}

func (m *operatorModel) retainServiceFrameObservation() {
	if summary, ok := m.admittedServiceDetailSummary(); ok {
		m.retainServiceFrameSummary(summary)
		return
	}
	if summary, ok := m.admittedOverviewServiceSummary(); ok {
		m.retainServiceFrameSummary(summary)
	}
}

// selectedServiceObservation follows the same identity/admission checks as the
// service chrome: another service, epoch, binding, stale or failed observation
// never contributes its title, description or state.
func (m operatorModel) selectedServiceObservation() api.OperatorService {
	service := api.OperatorService{ServiceID: m.service}
	found := false
	if row, ok := m.admittedOverviewServiceSummary(); ok {
		service, found = row, true
	}
	if summary, ok := m.admittedServiceDetailSummary(); ok {
		service, found = summary, true
	}
	workspace := m.currentWorkspace()
	if workspace.HeaderOnly && workspace.Header != nil && workspace.Header.Summary.ServiceID == m.service {
		service, found = workspace.Header.Summary, true
	}
	if m.workspace.Header != nil && m.workspace.HeaderError == "" && m.workspace.Service == m.service &&
		m.workspace.Ticket.Connection == m.epoch && m.workspace.Ticket.Binding == m.binding &&
		m.workspace.Header.Summary.ServiceID == m.service {
		service, found = m.workspace.Header.Summary, true
	}
	if !found && m.navigationLevel() == 3 && m.serviceFrameRetained.Valid &&
		m.serviceFrameRetained.Epoch == m.epoch && m.serviceFrameRetained.Binding == m.binding &&
		m.serviceFrameRetained.ServiceID == m.service {
		service = m.serviceFrameRetained.Summary
	}
	return service
}

func (m operatorModel) serviceActorLabel() string {
	selection, ok := m.pageSelections["service_access"]
	if !ok || selection.Epoch != m.epoch || selection.Binding != m.binding || selection.Service != m.service {
		return ""
	}
	for _, row := range m.serviceSecurity.Rows {
		if row.Actor != nil {
			actor := operatorText(strings.TrimSpace(row.Actor.ActorKind))
			if actor != "" && actor != "?" {
				return actor
			}
			return ""
		}
	}
	return ""
}

func (m operatorModel) serviceFrameTitle() string {
	service := m.selectedServiceObservation()
	id := operatorText(service.ServiceID)
	if id == "" {
		id = operatorText(m.service)
	}
	name := operatorText(strings.TrimSpace(service.DisplayName))
	if name == "" {
		return id
	}
	return id + " · " + name
}

func (m operatorModel) serviceFrameSubtitle() string {
	if m.serviceTaskFrameActive() {
		label := m.serviceTaskLabel()
		if label == "" {
			label = "Task"
		}
		return "L3 · " + label
	}
	if m.navigationLevel() == 2 && m.service != "" {
		for _, section := range operatorServiceSections {
			if m.navigationSectionCurrent(section) {
				return section.Label
			}
		}
		return operatorViewLabel(m.journey)
	}
	return ""
}

func serviceActionTitle(action string) string {
	switch action {
	case "service_start", "service_stop", "service_restart", "service_reload", "service_remove_retain_data":
		return serviceShortcutLabel(action)
	case "setup_step_run":
		return "Run setup step"
	case "declared_action_run":
		return "Run declared action"
	case "config_patch":
		return "Review configuration changes"
	case "service_meta_patch":
		return "Edit metadata"
	}
	if action == "" {
		return ""
	}
	if label := operatorLifecycleLabel(action); label != "Action" {
		return label
	}
	return operatorText(strings.ReplaceAll(action, "_", " "))
}

func (m operatorModel) serviceTaskLabel() string {
	if label := m.navigationTaskLabel(); label != "" && label != "Task" {
		return label
	}
	switch m.draft.Action {
	case "setup_step_run":
		if m.draft.StepID != "" {
			return "Setup step: " + operatorText(m.draft.StepID)
		}
		return "Setup step"
	case "service_remove_retain_data":
		return "Remove service"
	case "declared_action_run":
		if m.draft.DeclaredID != "" {
			return "Declared action: " + operatorText(m.draft.DeclaredID)
		}
		return "Declared action"
	case "config_patch":
		if m.draft.Catalog != nil && m.draft.Selector != "" {
			return "Collection editor: " + operatorText(m.draft.Selector)
		}
		if m.draft.Selector != "" {
			return "Field editor: " + operatorText(m.draft.Selector)
		}
		return "Configuration editor"
	case "service_meta_patch":
		return "Edit metadata"
	}
	if action := m.serviceTaskAction(); action != "" {
		if label := serviceActionTitle(action); label != "" {
			return label
		}
	}
	if label := operatorViewLabel(m.journey); label != "" {
		return label
	}
	return "Task"
}

func (m operatorModel) draftStatusLine() string {
	d := m.draft
	switch d.Action {
	case "config_patch":
		if d.Preview != nil {
			return "Review configuration changes"
		}
		if d.Catalog != nil && d.Selector != "" {
			return "Editing collection " + operatorText(d.Selector)
		}
		if d.Selector != "" {
			return "Editing " + operatorText(d.Selector)
		}
		return "Editing configuration"
	case "setup_step_run":
		if d.StepID != "" {
			return "Editing setup step " + operatorText(d.StepID)
		}
		return "Editing setup step"
	case "service_remove_retain_data":
		return "Review removal"
	case "declared_action_run":
		if d.DeclaredID != "" {
			return "Run declared action " + operatorText(d.DeclaredID)
		}
		return "Run declared action"
	}
	if title := serviceActionTitle(d.Action); title != "" {
		return title
	}
	if d.Action == "" {
		return "Editing"
	}
	return "Editing " + operatorText(strings.ReplaceAll(d.Action, "_", " "))
}

func (m operatorModel) serviceTaskAction() string {
	if m.draft.Action != "" && m.draft.Service == m.service {
		return m.draft.Action
	}
	if m.operation != nil && m.operation.Operation.ServiceID == m.service {
		return m.operation.Operation.ActionID
	}
	return ""
}

func (m operatorModel) serviceState() string {
	if op := m.operation; op != nil {
		operation := op.Operation
		matches := operation.ServiceID == m.service
		for _, target := range operation.Targets {
			if target == m.service {
				matches = true
				break
			}
		}
		if matches {
			status := strings.ToLower(strings.TrimSpace(operation.Status))
			outcome := ""
			if operation.Outcome != nil {
				outcome = strings.ToLower(strings.TrimSpace(*operation.Outcome))
			}
			if status == "failed" || status == "denied" || outcome == "failed" {
				return "failed"
			}
			if !operation.CanClear() {
				switch operation.ActionID {
				case "service_start", "service_restart":
					return "starting"
				case "service_stop":
					return "stopping"
				}
			}
		}
	}
	service := m.selectedServiceObservation()
	running := strings.ToLower(strings.TrimSpace(service.Running))
	health := strings.ToLower(strings.TrimSpace(service.HealthStatus))
	switch running {
	case "yes", "running":
		if health == "failed" || health == "unhealthy" {
			return "failed"
		}
		return "running"
	case "no", "stopped":
		return "stopped"
	case "starting":
		return "starting"
	case "stopping":
		return "stopping"
	case "failed", "error":
		return "failed"
	}
	if health == "failed" || health == "unhealthy" {
		return "failed"
	}
	return "unknown"
}

func (m operatorModel) serviceStateBadge() (string, string) {
	switch m.serviceState() {
	case "running":
		return "● Running", "ok"
	case "stopped":
		return "■ Stopped", "muted"
	case "starting":
		return "◌ Starting", "warn"
	case "stopping":
		return "◌ Stopping", "warn"
	case "failed":
		return "✕ Failed", "danger"
	}
	return "", ""
}

func (m operatorModel) serviceInboxField() string {
	label := m.fleetInboxLabel()
	if label == "" || strings.HasPrefix(label, "?") {
		return ""
	}
	count := strings.Fields(label)
	if len(count) == 0 || count[0] == "" || count[0] == "?" {
		return ""
	}
	return "inbox " + count[0]
}

func (m operatorModel) serviceConnectionHeader(width int) string {
	profile := operatorText(m.connection)
	if profile == "" {
		profile = "default"
	}
	origin := ""
	if metadata, ok := m.connections.(interface{ CurrentProfile() api.ConnectionProfile }); ok {
		if parsed, err := url.Parse(metadata.CurrentProfile().URL); err == nil {
			origin = operatorText(parsed.Host)
		}
	}
	if origin != "" {
		profile += "@" + origin
	}
	fields := []string{}
	if m.serviceTaskFrameActive() {
		if label := m.serviceFrameSubtitle(); label != "" {
			fields = append(fields, label)
		}
	}
	if profile != "" {
		fields = append(fields, profile)
	}
	if live := m.observationStatus(m.observationTime()); live != "" {
		fields = append(fields, live)
	}
	if actor := m.serviceActorLabel(); actor != "" && actor != "?" {
		fields = append(fields, actor)
	}
	if inbox := m.serviceInboxField(); inbox != "" {
		fields = append(fields, inbox)
	}
	// Fields are ordered endpoint, live, actor, inbox. Dropping the last field
	// drops inbox, then actor, then live, then endpoint, never mid-word.
	for len(fields) > 0 && 4+len("Service Lasso")+serviceHeaderFieldWidth(fields) > width {
		fields = fields[:len(fields)-1]
	}
	rest := "Service Lasso"
	for _, field := range fields {
		rest += "  " + field
	}
	brand := operatorRender(operatorBrandStyle, " SL ")
	bandWidth := max(0, width-4)
	rest = ansi.Truncate(rest, bandWidth, "")
	rest = padLine(rest, bandWidth)
	return brand + operatorRender(operatorBandStyle.Bold(true), rest)
}

func serviceHeaderFieldWidth(fields []string) int {
	width := 0
	for _, field := range fields {
		width += 2 + ansi.StringWidth(field)
	}
	return width
}

func (m operatorModel) serviceRailItems() []ui.RailItem {
	items := make([]ui.RailItem, 0, len(operatorServiceSections))
	cursor := -1
	if m.railFocused && m.navigationLevel() == 2 && m.service != "" {
		cursor = m.l2RailCursor
	}
	for index, section := range operatorServiceSections {
		label := section.Label
		if section.Key == "d" && label == "Dependencies" {
			label = "Deps"
		}
		items = append(items, ui.RailItem{
			Key:    section.Key,
			Label:  label,
			Active: m.navigationSectionCurrent(section),
			Cursor: index == cursor,
		})
	}
	return items
}

func (m operatorModel) serviceRunningState() string {
	switch m.serviceState() {
	case "running":
		return "yes"
	case "stopped":
		return "no"
	}
	return ""
}

type serviceFooterOption struct {
	text  string
	keep  int
	order int
	key   string
}

func serviceFooterLabel(key, help string) string {
	fields := strings.Fields(help)
	if len(fields) == 0 {
		return ""
	}
	rest := strings.TrimSpace(strings.TrimPrefix(help, fields[0]))
	if rest == "" {
		return ""
	}
	switch key {
	case "s":
		return "S " + strings.ToLower(rest)
	case "x":
		return "X " + strings.ToLower(rest)
	case "r":
		return "R " + strings.ToLower(rest)
	case "l":
		return "L " + strings.ToLower(rest)
	case "d":
		return "D " + strings.ToLower(rest)
	case "a":
		return "A " + strings.ToLower(rest)
	case "f5":
		return "F5 " + strings.ToLower(rest)
	case "esc":
		return "Esc " + strings.ToLower(rest)
	case "tab":
		return "Tab panels"
	case "?":
		return "? " + strings.ToLower(rest)
	}
	return ""
}

func (m operatorModel) serviceFooterLabels() (map[string]string, string) {
	labels := map[string]string{}
	helpLabel := ""
	owner := m
	owner.helpOpen = false
	for _, binding := range owner.bindings().ForScope(owner.keyScope()) {
		enabled, _ := binding.Enabled(m)
		if !enabled || !binding.Footer || binding.Help == "" {
			continue
		}
		for _, key := range binding.Keys.Keys() {
			lower := strings.ToLower(key)
			switch lower {
			case "s", "x", "r", "l", "d", "f5", "esc":
				if lower == "x" && key == "x" && binding.Help == "x clear settled" {
					labels["clear"] = "x clear settled"
					continue
				}
				if _, exists := labels[lower]; !exists {
					if label := serviceFooterLabel(lower, binding.Help); label != "" {
						labels[lower] = label
					}
				}
			case "a":
				if key == "A" && binding.Help == "A Approve publisher" {
					labels["approve"] = "A approve"
				}
			case "c":
				if key == "C" && binding.Help == "C cancel" {
					labels["cancel"] = "C cancel"
				}
			case "tab":
				if key == "tab" {
					labels["tab"] = "Tab panels"
				}
			case "?":
				if binding.Kind == Global && helpLabel == "" {
					if label := serviceFooterLabel("?", binding.Help); label != "" {
						helpLabel = label
					}
				}
			}
		}
	}
	return labels, helpLabel
}

func (m operatorModel) serviceTaskFooterParts(width int) ([]string, string) {
	owner := m
	owner.helpOpen = false
	options := []serviceFooterOption{}
	help := ""
	seen := map[string]bool{}
	for _, binding := range owner.bindings().ForScope(owner.keyScope()) {
		enabled, _ := binding.Enabled(m)
		if !enabled || !binding.Footer || binding.Help == "" {
			continue
		}
		if binding.Kind == Global {
			if strings.HasPrefix(binding.Help, "?") && help == "" {
				help = "? help"
			}
			continue
		}
		if strings.HasPrefix(binding.Help, "Editor ") || seen[binding.Help] {
			continue
		}
		seen[binding.Help] = true
		options = append(options, serviceFooterOption{text: binding.Help, keep: 1000 - len(options), order: len(options)})
	}
	join := func(items []serviceFooterOption) string {
		parts := make([]string, len(items))
		for i, item := range items {
			parts[i] = item.text
		}
		return strings.Join(parts, "  ")
	}
	helpWidth := ansi.StringWidth(help)
	for len(options) > 0 {
		left := join(options)
		reserve := helpWidth
		if help != "" {
			reserve++
		}
		if ansi.StringWidth(left)+reserve <= width {
			return footerOptionTexts(options), help
		}
		drop := 0
		for i := 1; i < len(options); i++ {
			if options[i].keep < options[drop].keep || options[i].keep == options[drop].keep && options[i].order > options[drop].order {
				drop = i
			}
		}
		options = append(options[:drop], options[drop+1:]...)
	}
	return nil, help
}

func (m operatorModel) serviceFooterParts(width int) ([]string, string) {
	if m.service != "" && m.navigationLevel() == 3 {
		return m.serviceTaskFooterParts(width)
	}
	labels, help := m.serviceFooterLabels()
	options := []serviceFooterOption{}
	add := func(key string, keep int) {
		if label := labels[key]; label != "" {
			options = append(options, serviceFooterOption{text: label, keep: keep, order: len(options), key: key})
		}
	}
	running := m.serviceRunningState()
	switch running {
	case "no", "stopped":
		add("s", 1)
	case "yes", "running":
		add("x", 1)
		add("r", 1)
	}
	add("l", 3)
	add("d", 2)
	add("approve", 5)
	add("tab", 4)
	add("f5", 4)
	add("esc", 5)
	add("cancel", 6)
	add("clear", 2)

	join := func(items []serviceFooterOption) string {
		parts := make([]string, len(items))
		for i, item := range items {
			parts[i] = item.text
		}
		return strings.Join(parts, "  ")
	}
	helpWidth := ansi.StringWidth(help)
	for len(options) > 0 {
		left := join(options)
		reserve := helpWidth
		if help != "" {
			reserve++
		}
		if ansi.StringWidth(left)+reserve <= width {
			return footerOptionTexts(options), help
		}
		drop := 0
		for i := 1; i < len(options); i++ {
			if options[i].keep < options[drop].keep || options[i].keep == options[drop].keep && options[i].order > options[drop].order {
				drop = i
			}
		}
		options = append(options[:drop], options[drop+1:]...)
	}
	return nil, help
}

func footerOptionTexts(options []serviceFooterOption) []string {
	texts := make([]string, len(options))
	for i, option := range options {
		texts[i] = option.text
	}
	return texts
}

func (m operatorModel) serviceFooter(width int) string {
	groups, help := m.serviceFooterParts(width)
	left := strings.Join(groups, "  ")
	leftWidth := ansi.StringWidth(left)
	rightWidth := ansi.StringWidth(help)
	if leftWidth+rightWidth+1 > width {
		left = ansi.Truncate(left, max(0, width-rightWidth-1), "")
		leftWidth = ansi.StringWidth(left)
	}
	gap := width - leftWidth - rightWidth
	if gap < 1 && help != "" {
		gap = 1
	}
	return padLine(left+strings.Repeat(" ", max(0, gap))+help, width)
}

func (m operatorModel) serviceViewsRailItems() []ui.RailItem {
	entries := m.l2RailEntries()
	items := make([]ui.RailItem, 0, len(entries))
	cursor := -1
	if m.railFocused && m.navigationLevel() == 2 && m.service != "" {
		cursor = m.l2RailCursor
	}
	for index, entry := range entries {
		switch entry.Kind {
		case l2RailServiceSection:
			items = append(items, ui.RailItem{
				Key:    entry.Section.Key,
				Label:  entry.Label,
				Raw:    true,
				Active: entry.Active,
				Cursor: index == cursor,
			})
		case l2RailServiceHeader:
			items = append(items, ui.RailItem{
				Label:  entry.Label,
				Raw:    true,
				Bold:   true,
				Active: false,
				Cursor: index == cursor,
			})
		case l2RailL1Root:
			items = append(items, ui.RailItem{
				Label:  entry.Label,
				Raw:    true,
				Bold:   true,
				Active: entry.Active,
				Cursor: index == cursor,
			})
		case l2RailL1Sub:
			items = append(items, ui.RailItem{
				Label:    entry.Label,
				Raw:      true,
				NoMarker: true,
				Active:   entry.Active,
				Cursor:   index == cursor,
			})
		}
	}
	return items
}

func (m operatorModel) serviceFrame() ui.ServiceScreen {
	width := max(1, m.width)
	title := m.serviceFrameTitle()
	subtitle := m.serviceFrameSubtitle()
	rightTitle := title
	if subtitle != "" {
		rightTitle += " · " + subtitle
	}
	badge, tone := m.serviceStateBadge()
	theme := operatorUITheme()
	color := theme.Muted
	switch tone {
	case "ok":
		color = theme.OK
	case "warn":
		color = theme.Warn
	case "danger":
		color = theme.Danger
	}
	groups, help := m.serviceFooterParts(width)
	frame := ui.ServiceScreen{
		Header:          m.serviceConnectionHeader(width),
		TopLeft:         "Views",
		TopRight:        rightTitle,
		Badge:           badge,
		BadgeColor:      color,
		TopLeftFocused:  m.railFocused,
		TopRightFocused: !m.railFocused,
		Rail:            m.serviceViewsRailItems(),
		RailWidth:       l1RailWidthFor(width),
		RailPlain:       true,
		FooterGroups:    groups,
		FooterHelp:      help,
		FooterInset:     1,
	}
	if m.railFocused && m.navigationLevel() == 2 && m.service != "" {
		frame.FooterHints = []ui.FooterHint{
			{Key: "↑/↓", Label: "tree"},
			{Key: "Enter", Label: "open/stay"},
			{Key: "→", Label: "expand/open/stay"},
			{Key: "Tab", Label: "panels"},
			{Key: "Esc", Label: "back"},
			{Key: "←", Label: "collapse"},
			{Key: "Ctrl+Enter", Label: "open+focus Main"},
		}
		frame.FooterHelpHint = &ui.FooterHint{Key: "?", Label: "help"}
	}
	return frame
}

func wrapServiceLinesWithMap(lines []string, width int) ([]string, []int) {
	starts := make([]int, len(lines))
	out := make([]string, 0, len(lines))
	for i, line := range lines {
		starts[i] = len(out)
		out = append(out, wrapServiceLine(line, width)...)
	}
	return out, starts
}

func (m operatorModel) warningLineText() string {
	if m.service != "" && !m.observationRetained(m.observationTime()) {
		return "Notice: " + m.warning
	}
	return "Retained warning: " + m.warning
}

func (m operatorModel) styleServiceContentLine(line string, width int) string {
	if strings.Contains(line, "\x1b") {
		return padServiceLine(line, width)
	}
	style := operatorBaseStyle
	check := strings.TrimLeft(line, " ")
	switch {
	case strings.HasPrefix(check, "> "):
		style = operatorFocusStyle
	case strings.HasPrefix(check, "Error:"):
		style = tuiErrorStyle
	case strings.HasPrefix(check, "Notice:"), strings.HasPrefix(check, "Retained warning:"), strings.HasPrefix(check, "Storage custody:"), strings.HasPrefix(check, "Original service refresh failed:"):
		style = tuiWarningStyle
	case strings.HasPrefix(check, "L1 "), strings.HasPrefix(check, "L2 "), strings.HasPrefix(check, "L3 "):
		style = tuiMetaStyle
	}
	return operatorRender(style, padServiceLine(operatorText(line), width))
}

func (m operatorModel) renderServiceContent(content []string) string {
	if m.width <= 0 || m.height <= 0 {
		return ""
	}
	paneWidth := m.serviceContentPaneWidth()
	width := m.serviceContentWidth()
	height := m.serviceContentHeight()
	inset := strings.Repeat(" ", serviceContentInsetLeft)
	styled := make([]string, 0, len(content))
	for _, line := range content {
		for _, part := range wrapServiceLine(line, width) {
			styled = append(styled, m.styleServiceContentLine(inset+part, paneWidth))
		}
	}
	if len(styled) > height {
		styled = styled[:height]
	}
	frame := m.serviceFrame()
	return m.renderScreen(ui.Screen{Body: styled, Service: &frame})
}
