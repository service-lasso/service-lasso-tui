package app

import (
	"fmt"
	"os"
	"strconv"
	"strings"
	"unicode"

	"github.com/charmbracelet/x/ansi"
	"github.com/mattn/go-isatty"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

var (
	tuiMetaStyle    = operatorBaseStyle.Foreground(operatorMuted)
	tuiErrorStyle   = operatorBaseStyle.Bold(true).Foreground(operatorCoral)
	tuiWarningStyle = operatorBaseStyle.Foreground(operatorAmber)
)

// tuiColorForced lets tests exercise styling without a real terminal. It is
// never set in production, and NO_COLOR still wins over it and over any theme.
var tuiColorForced *bool

func tuiColorEnabled() bool {
	if os.Getenv("NO_COLOR") != "" {
		return false
	}
	if tuiColorForced != nil {
		return *tuiColorForced
	}
	return isatty.IsTerminal(os.Stdout.Fd()) || isatty.IsCygwinTerminal(os.Stdout.Fd())
}

// Only application-owned layout inserts control bytes. File/log/payload text
// retains literal data in its draft and is escaped at this rendering boundary.
func operatorText(value string) string {
	var out strings.Builder
	for _, r := range value {
		if unicode.IsControl(r) || r == '\u2028' || r == '\u2029' {
			quoted := strconv.QuoteRune(r)
			out.WriteString(quoted[1 : len(quoted)-1])
		} else {
			out.WriteRune(r)
		}
	}
	return out.String()
}
func operatorReason(value api.OperatorAvailability) string {
	if value.Available {
		return "available"
	}
	if value.ReasonCode == nil {
		return "unavailable"
	}
	switch *value.ReasonCode {
	case "unsupported_capability":
		return "unsupported"
	case "authentication_required":
		return "sign in required"
	case "permission_denied":
		return "permission denied"
	case "confirmation_required":
		return "confirmation required"
	case "binding_stale":
		return "context changed"
	case "revision_conflict":
		return "changed since loaded"
	case "source_unavailable":
		return "source unavailable"
	case "source_corrupt":
		return "stored data needs recovery"
	case "dependency_blocked":
		return "dependencies blocked"
	case "ownership_unknown":
		return "ownership needs reconciliation"
	case "storage_unavailable":
		return "storage unavailable"
	case "not_configured":
		return "not configured"
	case "no_mutation_required":
		return "already in requested state"
	case "service_running":
		return "service running; stop it before removal"
	case "service_protected":
		return "protected service"
	case "service_has_dependents":
		return "has registered dependents"
	case "platform_unsupported":
		return "unsupported on this platform (retained-data custody unavailable)"
	default:
		return "unavailable"
	}
}
func operatorLifecycleLabel(id string) string {
	switch id {
	case "service_install":
		return "Install"
	case "service_configure":
		return "Configure"
	case "service_start":
		return "Start"
	case "service_stop":
		return "Stop"
	case "service_restart":
		return "Restart"
	case "service_reload":
		return "Reload"
	case "update_check":
		return "Check updates"
	case "update_download":
		return "Download update"
	default:
		return "Action"
	}
}
func (m operatorModel) rowLines() []string {
	if !m.pageSelectionCurrent() {
		return nil
	}
	if m.observationDisplayBlocked() && m.journey != "metadata" {
		return nil
	}
	if m.formReadFailed() && !(m.journey != "metadata" && m.observationCanRenderRetained()) {
		if m.journey == "metadata" {
			return []string{"favorite=unknown", "layout: unknown", "revision: unknown"}
		}
		return nil
	}
	rows := []string{}
	switch m.journey {
	case "overview":
		for _, r := range m.overviewServices() {
			line := fmt.Sprintf("%s  %s  installed=%s configured=%s running=%s health=%s update=%s favorite=%s", r.ServiceID, r.DisplayName, r.Installed, r.Configured, r.Running, r.HealthStatus, r.UpdateStatus, m.favoriteLabel(r.ServiceID, r.Generation))
			if label, _, ok := m.serviceApprovalDisplay(r.ServiceID); ok {
				line += " approval=" + label
			}
			rows = append(rows, line)
		}
	case "detail":
		if m.detail != nil {
			r := m.detail
			rows = append(rows, "")
			switch m.detailTab {
			case 3:
				rows = append(rows, "Enter opens the managed terminal attachment.")
			case 1:
				rows = append(rows, m.dependencySectionRows()...)
			case 2:
				if len(r.Endpoints) == 0 {
					rows = append(rows, "No endpoints reported.")
				}
				for _, ep := range r.Endpoints {
					port := "unknown"
					if ep.Port != nil {
						port = strconv.Itoa(*ep.Port)
					}
					rows = append(rows, fmt.Sprintf("%s %s port=%s %s", ep.Label, ep.Protocol, port, operatorReason(ep.Availability)))
				}
			default:
				rows = m.serviceOverviewSemanticRows()
			}
		}
	case "graph":
		for _, row := range m.graphTreeRows() {
			rows = append(rows, row.Label)
		}
	case "variables":
		rows = operatorVariableRows(m.variables.Rows)
	case "endpoints":
		for _, r := range m.endpoints.Rows {
			port := "unknown"
			if r.Port != nil {
				port = strconv.Itoa(*r.Port)
			}
			rows = append(rows, fmt.Sprintf("%s %s port=%s %s", r.Label, r.Protocol, port, operatorReason(r.Availability)))
		}
	case "fleet":
		return m.fleetRows()
	case "recovery":
		return m.recoveryRows()
	case "lifecycle":
		if m.lifecycle != nil {
			for _, r := range m.lifecycle.Capabilities {
				rows = append(rows, operatorLifecycleLabel(r.ID)+" "+operatorReason(r.Availability))
			}
			if pinnedClientService(m.service) {
				rows = append(rows, "Check new releases")
			}
		}
		if m.actionsReadWarning != "" {
			rows = append(rows, "Declared actions unavailable · "+m.actionsReadWarning)
		}
		if m.actions != nil {
			for _, action := range m.actions.Actions {
				rows = append(rows, "Declared · "+action.ActionID+" · "+operatorReason(action.Availability))
			}
		}
	case "metadata":
		if m.meta != nil {
			favorite := "unknown"
			if m.meta.Favorite != nil {
				favorite = strconv.FormatBool(*m.meta.Favorite)
			}
			rows = append(rows, "favorite="+favorite)
			if !m.meta.Availability.Available {
				rows = append(rows, "layout: unknown")
			} else if m.meta.Position == nil {
				rows = append(rows, "layout: automatic")
			} else {
				rows = append(rows, fmt.Sprintf("layout: %d,%d", m.meta.Position.X, m.meta.Position.Y))
			}
			revision := "unknown"
			if m.meta.SourceRevision != nil {
				revision = *m.meta.SourceRevision
			}
			rows = append(rows, "revision: "+revision, operatorReason(m.meta.Availability))
		}
	case "config":
		if m.configTab == 1 {
			rows = append(rows, m.configHistoryRows()...)
		} else if m.config != nil {
			for _, f := range m.config.Fields {
				rows = append(rows, f.Selector+operatorConfigValue(f)+" ["+f.Type+"] "+operatorReason(f.Availability)+fmt.Sprintf(" readonly=%t", f.Readonly))
			}
			for _, c := range m.config.Catalogs {
				rows = append(rows, fmt.Sprintf("%s [%s] entries=%d slots=%d %s", c.Selector, c.Type, len(c.Entries), len(c.Slots), operatorReason(c.Availability)))
			}
		}
	case "setup":
		if m.setup != nil {
			for _, r := range m.setup.Steps {
				status := "no last run"
				if r.Status != nil {
					status = *r.Status
				}
				rows = append(rows, r.StepID+" "+r.Description+" ["+status+"] "+operatorReason(r.Availability))
			}
		}
	case "declared_actions":
		if m.actions != nil {
			for _, r := range m.actions.Actions {
				rows = append(rows, r.ActionID+" "+r.Description+" "+operatorReason(r.Availability))
			}
		}
	case "updates":
		if m.updates != nil {
			r := m.updates
			install := "unavailable"
			if r.Availability.Available && r.CandidateID != nil && r.ExpectedRevision != nil {
				install = "available"
			}
			rows = append(rows, "Check updates", "Download update", "Install update — "+install, "mode: "+r.Mode, "running service: "+r.RunningService, "check status: "+r.CheckStatus)
			if r.CandidateID != nil {
				rows = append(rows, "candidate: "+*r.CandidateID)
			}
			rows = append(rows, operatorReason(r.Availability))
		}
	case "health_history":
		for _, r := range m.health.Rows {
			rows = append(rows, r.Status+" "+r.Summary)
		}
	case "history":
		for _, r := range m.history.Rows {
			outcome := "pending"
			if r.Outcome != nil {
				outcome = *r.Outcome
			}
			rows = append(rows, r.Kind+" "+r.Status+" "+r.Phase+" "+outcome+" "+r.Summary)
		}
	case "inbox":
		for _, r := range m.inbox.Rows {
			rows = append(rows, r.ServiceID+" "+r.Kind+" "+r.Status+" "+r.Visibility+" "+r.Summary)
		}
	case "queue":
		for _, r := range m.queue.Rows {
			rows = append(rows, r.ServiceID+" "+r.Kind+" "+r.Status+" "+r.Summary)
		}
	case "audit":
		for _, r := range m.audit.Rows {
			rows = append(rows, r.Time+" "+r.Actor+" "+r.Action+" "+r.Status+" ["+r.Integrity+"] "+r.Summary)
		}
	case "logs":
		for _, r := range m.logViewerRows() {
			flag := ""
			if r.Truncated {
				flag = " [truncated]"
			}
			rows = append(rows, r.Time+" "+r.Stream+" "+r.Text+flag)
		}
	case "removal":
		if m.removal != nil {
			if !m.removal.Availability.Available {
				rows = append(rows, "Removal unavailable: "+operatorReason(m.removal.Availability))
			}
			for _, r := range m.removal.Categories {
				rows = append(rows, r.Code+": "+r.Disposition)
			}
		}
	case "service_access":
		rows = m.serviceAccessRows()
	case "service_secrets":
		rows = m.serviceSecretsRows()
	case "security":
		rows = append(rows, m.securityTableRows(m.security.Rows)...)
	case "mcp":
		rows = append(rows, operatorMcpRows(m.mcp.Rows)...)
	case "network":
		rows = append(rows, operatorNetworkRows(m.network.Rows)...)
	case "installed":
		rows = append(rows, operatorInstalledRows(m.installed.Rows)...)
	case "routes":
		rows = append(rows, operatorRoutesRows(m.routes.Rows)...)
	case "telemetry":
		rows = append(rows, operatorTelemetryRows(m.telemetry.Rows)...)
	case "secrets_broker":
		rows = append(rows, operatorSecretsBrokerRows(m.secretsBroker.Rows)...)
	case "catalog":
		rows = append(rows, operatorCatalogRows(m.catalog.Rows)...)
	case "register":
		rows = append(rows, operatorRegisterRows(m.register, m.registerUnsupported, m.registerStale)...)
	case "instances":
		if m.navigationLevel() == 1 {
			for _, instance := range m.instances.Rows {
				rows = append(rows, instance.Name+" ["+instance.Status+"] · "+instance.ID+operatorInstanceEndpoint(instance, m.connections))
			}
		} else {
			rows = append(rows, operatorInstancesRows(m.instances.Rows, m.connections)...)
		}
	}
	return rows
}
func (m operatorModel) formStatus() (string, bool) {
	if !m.pageSelectionCurrent() {
		return "", false
	}
	if m.formReadFailed() {
		return "Form: current read unavailable; retained values need refresh", true
	}
	var availability *api.OperatorAvailability
	switch m.journey {
	case "lifecycle":
		if m.lifecycle != nil {
			availability = &m.lifecycle.Availability
		}
	case "config":
		if m.configTab == 1 {
			return "", false
		}
		if m.config != nil {
			availability = &m.config.Availability
		}
	case "setup":
		if m.setup != nil {
			availability = &m.setup.Availability
		}
	case "declared_actions":
		if m.actions != nil {
			availability = &m.actions.Availability
		}
	case "removal":
		if m.removal != nil {
			availability = &m.removal.Availability
		}
	}
	if availability == nil {
		return "", false
	}
	if availability.Available {
		return "", false
	}
	return "Form: " + operatorReason(*availability), true
}
func (m operatorModel) rowCount() int {
	if m.serviceReadOnlyScrollable() {
		if lines, ok := m.serviceL2Lines(m.serviceContentWidth()); ok {
			count := 0
			width := m.serviceContentWidth()
			for _, line := range lines {
				count += len(wrapServiceLine(line, width))
			}
			return max(1, count)
		}
	}
	if m.journey == "logs" && m.focus != 0 {
		if m.formReadFailed() && !m.observationCanRenderRetained() {
			return 0
		}
		return len(m.logViewerRows())
	}
	return len(m.displayRows())
}
func (m operatorModel) stackDashboardReady() bool {
	return m.journey == "overview" && m.width >= operatorStackMinWidth && m.height >= operatorStackMinHeight && !m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired && m.operation == nil && m.warning == "" && m.custodyWarning == "" && m.terminalRefreshWarning == "" && len(m.fieldErrors) == 0
}
func (m operatorModel) View() string {
	if m.discardQuitReview {
		return m.discardQuitView()
	}
	if m.helpOpen {
		return m.operatorHelpView()
	}
	if m.settingsOpen {
		return m.settingsView()
	}
	if m.palette != nil {
		return m.paletteView()
	}
	if m.terminal != nil {
		return m.terminalView()
	}
	if m.usesActionModal() {
		return m.actionModalView()
	}
	if m.approvalModal != nil {
		return m.approvalModalView()
	}
	if m.navigationInspection != "" {
		if m.service != "" {
			width := max(1, m.serviceContentWidth())
			body := append([]string{m.navigationBreadcrumb()}, strings.Split(ansi.Wordwrap(operatorText(m.navigationInspection), width, ""), "\n")...)
			height := m.serviceContentHeight()
			if len(body) > height {
				body = body[:height]
			}
			return m.renderServiceContent(body)
		}
		w, h := max(1, m.width), max(1, m.height)
		_, contentWidth, innerHeight := m.l1Dimensions(w, h)
		body := append(strings.Split(ansi.Wordwrap(operatorText(m.navigationBreadcrumb()), max(1, contentWidth), ""), "\n"), strings.Split(ansi.Wordwrap(operatorText(m.navigationInspection), max(1, contentWidth), ""), "\n")...)
		if len(body) > innerHeight {
			body = body[:innerHeight]
		}
		root := m.l1RootLabel()
		sub := m.l1SubviewLabel()
		title := sub
		if title == "" {
			title = root
		}
		link := m.l1LinkState()
		return m.renderL1Frame(root, sub, title, link, body, nil, m.focus == 1 && !m.railFocused, m.navigationFooterHints(true), stackHelpHint(), nil)
	}
	if m.pinnedRelease != nil {
		return m.pinnedReleaseView()
	}
	if m.journey == "graph" && m.navigationLevel() == 1 && !m.useListFilterView() {
		return m.operatorGraphTreeView()
	}
	if m.useListFilterView() {
		return m.operatorListFilterView()
	}
	if m.useConfigTreeView() {
		return m.operatorConfigTreeView()
	}
	if m.useServiceDetailsView() {
		return m.operatorServiceDetailsView()
	}
	if m.journey == "fleet" && m.navigationLevel() == 1 && !m.useListFilterView() {
		return m.operatorFleetView()
	}
	if m.stackScreenEligible() {
		return m.operatorStackView()
	}
	if m.stackDashboardReady() {
		return m.operatorStackView()
	}
	if m.navigationLevel() == 1 && m.service == "" && m.journey != "overview" && !m.useListFilterView() {
		return m.operatorL1ListView()
	}
	if m.useFocusedLogView() {
		return m.operatorLogViewerView()
	}
	if m.useLogsView() {
		return m.operatorLogsView()
	}
	focusLine := -1
	editorLine := -1
	custodyLine := -1
	errorLine := -1
	warningLine := -1
	refreshWarningLine := -1
	operationLine := -1
	operationStatusLine := -1
	retainedLine := -1
	serviceL2 := m.serviceSectionChrome()
	serviceFrame := m.serviceFrameActive()
	var lines []string
	if !serviceFrame {
		lines = []string{"Service Lasso  operator/v2 · " + m.connection, m.navigationBreadcrumb() + "  " + m.filter()}
	}
	focus := ""
	if m.navigationLevel() == 3 {
		focus = "Editor"
	}
	if m.focus == 0 {
		focus = "Views"
	}
	tabWidth := m.width
	if tabWidth >= 80 {
		tabWidth -= 4
	}
	navRows := []string{ansi.Strip(m.operatorTabs(tabWidth))}
	if m.navigationLevel() == 1 {
		navRows = m.rootTabRows(tabWidth)
	}
	tabLine := -1
	tabEnd := 0
	serviceChromeEnd := 0
	if !serviceFrame {
		lines = append(lines, strings.TrimSuffix(m.operatorShellTitle()+"  ·  "+focus, "  ·  "))
		if m.navigationLevel() != 3 {
			tabLine = len(lines)
			lines = append(lines, navRows...)
		}
		tabEnd = len(lines)
	}
	if m.journey == "overview" {
		mode := "all"
		if m.favoritesOnly {
			mode = "favorites and unknown"
		}
		lines = append(lines, "Favorites: "+mode+" (F changes local filter)")
	}
	if notice := m.screenMinimumNotice(); notice != "" && m.height >= 18 {
		lines = append(lines, notice)
	}
	if m.discovery == nil {
		lines = append(lines, "Connecting to authenticated operator API...")
	}
	if m.loading {
		lines = append(lines, "Loading...")
	}
	if !m.pageSelectionCurrent() {
		label := "No read loaded for this selection."
		if operatorPagedJourney(m.journey) {
			label = "No snapshot loaded for this selection."
		}
		lines = append(lines, label)
	}
	if !serviceFrame {
		if status := m.snapshotStatus(); status != "" {
			lines = append(lines, status)
		}
	}
	if m.journey == "register" {
		if status := m.registerStatus(); status != "" {
			lines = append(lines, status)
		}
	}
	if status, unavailable := m.formStatus(); status != "" {
		if unavailable {
			errorLine = len(lines)
			if m.focus == 1 && len(m.rowLines()) == 0 {
				focusLine = errorLine
			}
		}
		lines = append(lines, status)
	}
	if m.journey == "config" && m.navigationLevel() == 2 {

	}
	if m.errorText != "" {
		errorLine = len(lines)
		lines = append(lines, "Error: "+m.errorText)
	}
	if m.warning != "" {
		warningLine = len(lines)
		lines = append(lines, m.warningLineText())
	}
	if m.approvalNotice != "" {
		lines = append(lines, "Approval: "+m.approvalNotice)
	}
	if m.terminalRefreshWarning != "" {
		refreshWarningLine = len(lines)
		lines = append(lines, "Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.")
	}
	if m.custodyWarning != "" {
		custodyLine = len(lines)
		lines = append(lines, "Storage custody: "+m.custodyWarning)
	}
	for _, field := range m.fieldErrors {
		lines = append(lines, field.Selector+": "+api.OperatorMessage(field.Code))
	}
	if m.operation != nil {
		op := m.operation.Operation
		operationLine = len(lines)
		id := "Operation " + op.OperationID
		status := op.ActionID + " " + op.Status + "/" + op.Phase
		operationStatusLine = len(lines) + 1
		lines = append(lines, id, "  "+status)
		lines = append(lines, "Targets: "+strings.Join(op.Targets, ", "))
		if m.operation.Result != nil {
			lines = append(lines, m.operation.Result.Summary)
		}
	}
	if m.catalogInstall != nil {
		lines = append(lines, m.catalogInstallLines()...)
	}
	if m.registerForm != nil {
		lines = append(lines, m.registerLines()...)
	}
	if m.terminalDetail != nil && m.operation != nil && m.terminalDetail.Summary.ServiceID == m.operation.Operation.ServiceID {
		state := m.terminalDetail.Summary
		lines = append(lines, "Observed original service "+state.ServiceID+": installed="+state.Installed+" configured="+state.Configured+" running="+state.Running)
	}
	if m.draft.Sent {
		retainedLine = len(lines)
		lines = append(lines, "Original request retained: "+m.draft.Action+". Read-only navigation; do not replay.")
	} else if m.draft.Retired {
		retainedLine = len(lines)
		lines = append(lines, "Previous request was denied before dispatch; its original draft is retained read-only.")
	} else if m.draft.Dirty || m.draft.Preview != nil {
		entryWidth := m.width
		if serviceFrame && m.navigationLevel() == 3 {
			entryWidth = m.serviceContentWidth()
		}
		showEntry := true
		switch m.draft.Action {
		case "service_start", "service_stop", "service_restart", "service_reload", "service_remove_retain_data", "service_install", "service_configure":
			showEntry = m.draft.Preview != nil
		case "setup_step_run":
			showEntry = m.draft.Preview != nil || len(m.draft.Fields) > 0 || m.draft.Selector != "" || m.draft.Text != ""
		}
		entryLine := m.editorLineWidth(entryWidth)
		if m.draft.Preview != nil {
			layout := m
			layout.draft.Selector = "Type confirmation"
			entryLine = layout.editorLineWidth(entryWidth)
		}
		if showEntry {
			lines = append(lines, m.draftStatusLine(), entryLine)
			editorLine = len(lines) - 1
			focusLine = editorLine
		} else {
			lines = append(lines, m.draftStatusLine())
		}
		payloadRows := m.payloadRows()
		for i, line := range payloadRows {
			if strings.HasPrefix(line, "> ") {
				focusLine = len(lines) + i
				if m.draft.ChoiceReview {
					payloadRows[i] = strings.TrimPrefix(line, "> ")
				}
				break
			}
		}
		lines = append(lines, payloadRows...)
		if m.draft.ChoiceReview && m.draft.Preview == nil {
			editorLine = -1
		}
		lines = append(lines, m.payloadReferenceRows()...)
		if m.draft.Preview != nil {
			review := m.previewRows()
			if serviceFrame && m.navigationLevel() == 3 {
				review = m.previewRowsWidth(m.serviceContentWidth())
			}
			if m.draft.PreviewReview && len(review) > 0 {
				offset := m.draft.PreviewOffset
				if offset < 0 {
					offset = 0
				}
				if offset >= len(review) {
					offset = len(review) - 1
				}
				focusLine = len(lines) + offset
				editorLine = -1
			}
			lines = append(lines, review...)
		}
	}
	if m.draft.Action == "setup_step_run" && m.draft.Dirty && !m.draft.Sent {
		if m.draft.SetupReview && m.draft.Preview == nil {
			review := m.setupOptionRows()
			offset := m.draft.SetupOffset
			if offset < 0 {
				offset = 0
			}
			if offset >= len(review) {
				offset = len(review) - 1
			}
			focusLine = len(lines) + offset
			editorLine = -1
			lines = append(lines, review...)
		} else {
			lines = append(lines, fmt.Sprintf("Setup options: force=%t include manual=%t", m.draft.Force, m.draft.IncludeManual), "Ctrl+f toggle force  Alt+m toggle manual steps", "Alt+PgUp/PgDn review setup options; Alt+Home return to field")
		}
	}
	if m.draft.Payload == nil && m.literalEditorInputAllowed() {
		lines = append(lines, "File content: Ctrl+n newline  Ctrl+t tab")
	}
	if m.quotedPayloadInputAllowed() {
		hint := "String content: Ctrl+v quote next character  Ctrl+n newline  Ctrl+t tab"
		if m.draft.LiteralNext {
			hint = "Quoted input armed: next character or control key becomes string data."
		}
		lines = append(lines, hint)
	}
	rows := m.displayRows()
	if m.navigationLevel() == 3 && m.draft.Action == "config_patch" && m.draft.Preview != nil {
		rows = nil
	}
	if m.navigationLevel() == 2 && m.navigationItem != "" {
		rows = []string{m.navigationItem}
	}
	paneCustom := false
	paneStart := len(lines)
	if serviceL2 && m.focus == 1 && m.navigationItem == "" {
		if paneLines, ok := m.serviceL2Lines(m.serviceContentWidth()); ok {
			paneCustom = true
			if m.journey == "variables" && m.variableCopyNotice != "" {
				lines = append(lines, m.variableCopyNotice)
			}
			lines = append(lines, paneLines...)
		}
	}
	configTaskTable := serviceFrame && m.navigationLevel() == 3 && m.journey == "config" &&
		m.draft.Action == "config_patch" && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired &&
		m.config != nil && m.pageSelectionCurrent() && !m.formReadFailed()
	if configTaskTable {
		lines = append(lines, m.serviceConfigEditorTable(m.serviceContentWidth())...)
	}
	if !paneCustom && !configTaskTable {
		if len(rows) == 0 && !m.loading && m.errorText == "" && m.pageSelectionCurrent() && !m.navigationTask() && m.operation == nil {
			empty := "No rows to display."
			if serviceL2 {
				empty = "No rows reported for this section."
				if m.journey == "removal" {
					empty = "No removal categories declared."
				}
				lines = append(lines, serviceDim(empty))
			} else {
				lines = append(lines, empty)
			}
		}
		if heading := m.structuredRowsHeading(); heading != "" && len(rows) > 0 {
			lines = append(lines, heading)
		}
		for i := 0; i < len(rows); i++ {
			prefix := "  "
			if i == m.row || m.navigationLevel() == 2 && m.navigationItem != "" && i == 0 {
				prefix = "> "
				if editorLine < 0 && !m.draft.PreviewReview && !m.draft.SetupReview && !(m.draft.ChoiceReview && m.draft.Preview == nil) {
					focusLine = len(lines)
				}
			}
			lines = append(lines, prefix+m.presentRow(i, rows[i]))
		}
	}
	if !serviceFrame && m.nextCursor() != nil {
		lines = append(lines, "More rows: n. Current view is incomplete.")
	}
	if m.draft.Action == "config_patch" && m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent {
		lines = append(lines, fmt.Sprintf("Staged configuration changes: %d", len(m.draft.ConfigOperations)), "Alt+Enter stage field  Alt+f next field  Alt+k add collection entry")
		for _, operation := range m.draft.ConfigOperations {
			lines = append(lines, operation.Op+" "+operation.Selector)
		}
		if catalog := m.draft.Catalog; catalog != nil && len(catalog.Slots) > 0 {
			slot := catalog.Slots[m.draft.SlotIndex%len(catalog.Slots)]
			lines = append(lines, fmt.Sprintf("Collection slot %d of %d (Alt+s)", m.draft.SlotIndex%len(catalog.Slots)+1, len(catalog.Slots)))
			if len(slot.Targets) > 0 {
				target := slot.Targets[m.draft.TargetIndex%len(slot.Targets)]
				lines = append(lines, "Target: "+target.TargetHandle+" (Alt+t)")
				if len(target.SourceHandles) > 0 {
					lines = append(lines, "Template source: "+target.SourceHandles[m.draft.SourceIndex%len(target.SourceHandles)]+" (Alt+r)")
				}
			}
		}
	}
	if entry := m.draft.EditEntry; entry != nil && len(entry.EditTargets) > 0 && !m.draft.Sent && m.draft.Preview == nil {
		target := entry.EditTargets[m.draft.TargetIndex%len(entry.EditTargets)]
		lines = append(lines, "Replacement target: "+target.TargetHandle+" (Alt+t)", operatorReason(target.Availability))
		if len(target.SourceHandles) > 0 {
			lines = append(lines, "Replacement template source: "+target.SourceHandles[m.draft.SourceIndex%len(target.SourceHandles)]+" (Alt+r)")
		}
	}
	if m.journey == "logs" {
		lines = append(lines, "Log search: "+m.logSearch+" (/ edit, Enter apply, Escape retain, empty clears)")
		if m.logSearchDraft != nil {
			copy := m
			copy.draft = *m.logSearchDraft
			editorLine = len(lines)
			focusLine = editorLine
			searchWidth := m.width
			if serviceFrame && m.navigationLevel() == 3 {
				searchWidth = m.serviceContentWidth()
			}
			lines = append(lines, copy.editorLineWidth(searchWidth))
		}
	}
	if m.declaredInspectionCurrent() {
		review := m.declaredInspectionRows()
		if len(review) > 0 {
			offset := m.declaredReadOffset
			if offset < 0 {
				offset = 0
			}
			if offset >= len(review) {
				offset = len(review) - 1
			}
			focusLine = len(lines) + offset
			lines = append(lines, review...)
		}
	} else if m.declaredInspectionAction() != nil {
		lines = append(lines, "Alt+PgUp/PgDn inspect declared schema and reference labels (read-only)")
	}
	if serviceFrame {
		if m.cancelReviewID != "" {
			lines = append(lines, "Cancel operation?  y confirm · Esc dismiss")
		}
		width := m.serviceContentWidth()
		height := m.serviceContentHeight()
		if m.serviceReadOnlyScrollable() && len(lines) > height {
			wrapped, _ := wrapServiceLinesWithMap(lines, width)
			header := lines
			body := []string{}
			if paneCustom && paneStart >= 0 && paneStart <= len(lines) {
				wrappedHeader, _ := wrapServiceLinesWithMap(lines[:paneStart], width)
				wrappedBody, _ := wrapServiceLinesWithMap(lines[paneStart:], width)
				header = wrappedHeader
				body = wrappedBody
			} else {
				header = nil
				body = wrapped
			}
			room := max(1, height-len(header))
			start := max(0, min(m.row, max(0, len(body)-room)))
			end := min(len(body), start+room)
			visible := append(append([]string{}, header...), body[start:end]...)
			if len(visible) > height {
				visible = visible[:height]
			}
			return m.renderServiceContent(visible)
		}
		wrapped, starts := wrapServiceLinesWithMap(lines, width)
		remap := func(index int) int {
			if index < 0 || index >= len(starts) {
				return index
			}
			return starts[index]
		}
		focusLine = remap(focusLine)
		pinnedWarning := warningLine
		if warningLine >= 0 && !m.observationRetained(m.observationTime()) {
			pinnedWarning = -1
		}
		pinned := []int{remap(custodyLine), remap(editorLine), remap(pinnedWarning), remap(refreshWarningLine), remap(errorLine), remap(retainedLine), remap(operationLine), remap(operationStatusLine)}
		visible := operatorViewport(wrapped, height, focusLine, pinned)
		return m.renderServiceContent(visible)
	}
	if !serviceFrame && m.service == "" && m.width >= 20 && m.height >= 4 {
		bodyStart := 3
		if tabLine >= 0 && tabEnd > tabLine {
			bodyStart = tabEnd
		}
		if bodyStart > len(lines) {
			bodyStart = len(lines)
		}
		body := []string{}
		if breadcrumb := m.navigationBreadcrumb(); breadcrumb != "" {
			body = append(body, " "+breadcrumb)
		}
		body = append(body, lines[bodyStart:]...)
		if m.cancelReviewID != "" {
			body = append(body, "Cancel operation?  y confirm · Esc dismiss")
		}
		w, h := max(1, m.width), max(1, m.height)
		_, contentWidth, innerHeight := m.l1Dimensions(w, h)
		wrapped := []string{}
		starts := make([]int, len(body))
		for i, line := range body {
			starts[i] = len(wrapped)
			wrapped = append(wrapped, wrapServiceLine(operatorText(line), max(1, contentWidth))...)
		}
		if len(wrapped) > innerHeight {
			target := len(wrapped) - 1
			if focusLine >= bodyStart && focusLine < len(lines) {
				index := focusLine - bodyStart + 1
				if index >= 0 && index < len(starts) {
					target = starts[index]
				}
			}
			start := max(0, min(target-(innerHeight-1), len(wrapped)-innerHeight))
			end := min(len(wrapped), start+innerHeight)
			wrapped = wrapped[start:end]
		}
		root := m.l1RootLabel()
		sub := m.l1SubviewLabel()
		title := sub
		if title == "" {
			title = root
		}
		link := m.l1LinkState()
		return m.renderL1Frame(root, sub, title, link, wrapped, nil, m.focus == 1 && !m.railFocused, m.navigationFooterHints(true), stackHelpHint(), nil)
	}
	footerStart := len(lines)
	if m.cancelReviewID != "" {
		lines = append(lines, "Cancel operation?  y confirm · Esc dismiss")
	} else {
		lines = append(lines, m.shellFooterLines()...)
	}
	pinned := []int{custodyLine, editorLine, warningLine, refreshWarningLine, errorLine, retainedLine, operationLine, operationStatusLine, 0, 1, 2, len(lines) - 2, len(lines) - 1}
	for i := tabLine; i < tabEnd && i >= 0; i++ {
		pinned = append(pinned, i)
	}
	for i := 1; i < serviceChromeEnd; i++ {
		pinned = append(pinned, i)
	}
	visible := operatorShellViewport(lines, m.height, focusLine, pinned, footerStart, tabLine, serviceChromeEnd, tabEnd)
	return m.operatorShell(visible)
}
