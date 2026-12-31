package app

import (
	"strings"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type l1CenteredLine struct {
	Text  string
	Style lipgloss.Style
}

func l1RailWidthFor(width int) int {
	if width >= 50 {
		return 17
	}
	return min(17, max(6, width/3))
}

func (m operatorModel) l1Dimensions(width, height int) (railWidth, contentWidth, innerHeight int) {
	w, h := max(1, width), max(1, height)
	railWidth = l1RailWidthFor(w)
	contentWidth = max(1, w-railWidth-3)
	innerHeight = max(0, h-1-1-2)
	return railWidth, contentWidth, innerHeight
}

func (m operatorModel) l1CenteredRows(width, height int, lines []l1CenteredLine) []string {
	if height <= 0 {
		return nil
	}
	rows := make([]string, height)
	blankStyle := operatorPlainStyle
	for i := range rows {
		rows[i] = operatorRender(blankStyle, strings.Repeat(" ", width))
	}
	if len(lines) == 0 {
		return rows
	}
	start := max(0, (height-len(lines))/2)
	for offset, item := range lines {
		row := start + offset
		if row < 0 || row >= len(rows) {
			continue
		}
		text := ansi.Truncate(item.Text, width, "")
		plainWidth := ansi.StringWidth(text)
		if plainWidth > width {
			text = ansi.Truncate(text, width, "")
			plainWidth = ansi.StringWidth(text)
		}
		left := max(0, (width-plainWidth)/2)
		right := max(0, width-left-plainWidth)
		style := item.Style
		rows[row] = operatorRender(style, strings.Repeat(" ", left)) +
			operatorRender(style, text) +
			operatorRender(style, strings.Repeat(" ", right))
	}
	return rows
}

func (m operatorModel) l1ConnectingLines(link stackLinkState, width int, lines []string) []l1CenteredLine {
	endpoint := m.stackCoreEndpoint()
	title := "Connecting to Core"
	if endpoint != "" {
		title += " at " + endpoint
	}
	title += "…"
	titleStyle := operatorPlainStyle.Bold(true)
	retryStyle := operatorPlainStyle.Foreground(operatorMuted)
	errorStyle := operatorPlainStyle
	out := []l1CenteredLine{
		{Text: title, Style: titleStyle},
		{Text: "Retrying every 2s", Style: retryStyle},
	}
	if link == stackLinkOffline && strings.TrimSpace(m.errorText) != "" {
		limit := max(1, width-2)
		wrapped := wrapPlainWords(strings.TrimSpace(operatorText(m.errorText)), limit)
		if len(wrapped) > 2 {
			wrapped = wrapped[:2]
			last := wrapped[len(wrapped)-1]
			if ansi.StringWidth(last)+1 <= limit {
				wrapped[len(wrapped)-1] = last + "…"
			}
		}
		for _, line := range wrapped {
			out = append(out, l1CenteredLine{Text: line, Style: errorStyle})
		}
	}
	if len(lines) > 0 {
		for _, line := range lines {
			out = append(out, l1CenteredLine{Text: line, Style: errorStyle})
		}
	}
	return out
}

func (m operatorModel) l1Header(width int, rootLabel, subLabel string, link stackLinkState) string {
	endpoint := m.stackCoreEndpoint()

	left := []headerSpan{
		{" SL ", operatorBrandStyle},
		{" ", operatorCanvasStyle},
		{"Service Lasso", operatorCanvasStyle.Bold(true)},
		{"   ", operatorCanvasStyle},
		{rootLabel, operatorCanvasStyle.Bold(true).Foreground(operatorTeal)},
	}
	if subLabel != "" {
		left = append(left,
			headerSpan{" ", operatorCanvasStyle},
			headerSpan{"›", operatorCanvasStyle.Foreground(operatorMuted)},
			headerSpan{" ", operatorCanvasStyle},
			headerSpan{subLabel, operatorCanvasStyle.Bold(true).Foreground(operatorTeal)},
		)
	} else {
		left = append(left, headerSpan{" ", operatorCanvasStyle})
	}

	stateStyle := operatorCanvasStyle.Bold(true).Foreground(operatorGreen)
	stateText := "● live"
	switch link {
	case stackLinkConnecting:
		stateStyle = operatorCanvasStyle.Bold(true).Foreground(operatorAmber)
		stateText = "◌ Connecting…"
	case stackLinkOffline:
		stateStyle = operatorCanvasStyle.Bold(true).Foreground(operatorCoral)
		stateText = "× offline"
	}
	right := []headerSpan{{stateText, stateStyle}}
	if endpoint != "" {
		right = append(right,
			headerSpan{" · ", operatorCanvasStyle.Foreground(operatorMuted)},
			headerSpan{endpoint, operatorCanvasStyle.Foreground(operatorMuted)},
		)
	}
	if link == stackLinkLive {
		if count, ok := m.stackInboxCount(); ok {
			right = append(right,
				headerSpan{"   " + count + " unread", operatorCanvasStyle.Bold(true).Foreground(operatorAmber)},
			)
		}
	}

	leftInset, rightMargin := 0, 2
	if width >= 40 {
		leftInset = 1
	}
	maxContent := max(0, width-leftInset-rightMargin)
	rightWidth := planeWidth(right)
	if rightWidth > maxContent {
		right = nil
		rightWidth = 0
	}
	leftWidth := planeWidth(left)
	if leftWidth+1+rightWidth > maxContent {
		// Drop the unread count before truncating location.
		if link == stackLinkLive && len(right) >= 4 {
			right = right[:len(right)-1]
			rightWidth = planeWidth(right)
		}
	}
	if leftWidth+1+rightWidth > maxContent {
		room := max(0, maxContent-rightWidth-1)
		leftText := renderHeaderSpans(left)
		leftText = ansi.Truncate(leftText, room, "")
		leftWidth = ansi.StringWidth(leftText)
		gap := max(0, maxContent-leftWidth-rightWidth)
		line := strings.Repeat(" ", leftInset) + leftText + strings.Repeat(" ", gap) + renderHeaderSpans(right) + strings.Repeat(" ", max(0, width-leftInset-leftWidth-gap-rightWidth-rightMargin))
		return ui.Fit(line, width)
	}
	gap := max(0, maxContent-leftWidth-rightWidth)
	line := operatorRender(operatorCanvasStyle, strings.Repeat(" ", leftInset)) +
		renderHeaderSpans(left) +
		operatorRender(operatorCanvasStyle, strings.Repeat(" ", gap)) +
		renderHeaderSpans(right) +
		operatorRender(operatorCanvasStyle, strings.Repeat(" ", max(0, width-leftInset-leftWidth-gap-rightWidth-rightMargin)))
	return ui.Fit(line, width)
}

type l1SubView struct {
	Label, Journey string
}

func (m operatorModel) l1Subviews(root int) []l1SubView {
	return m.l1SubviewsForRoot(root)
}

func (m operatorModel) l1RailItems() []ui.RailItem {
	entries := m.l1RailEntries()
	items := make([]ui.RailItem, 0, len(entries))
	cursor := -1
	if m.railFocused && m.navigationLevel() == 1 {
		cursor = m.l1RailCursor
	}
	for index, entry := range entries {
		if entry.IsSub {
			items = append(items, ui.RailItem{
				Label:    m.l1RailItemLabel(entry),
				Raw:      true,
				NoMarker: true,
				Active:   entry.Active,
				Cursor:   index == cursor,
			})
			continue
		}
		items = append(items, ui.RailItem{
			Label:  m.l1RailItemLabel(entry),
			Raw:    true,
			Active: entry.Active,
			Bold:   true,
			Cursor: index == cursor,
		})
	}
	return items
}

func (m operatorModel) l1RootLabel() string {
	return operatorRootLabels[operatorRoot(m.journey)]
}

func (m operatorModel) l1SubviewLabel() string {
	switch operatorRoot(m.journey) {
	case 0:
		if m.journey == "graph" {
			return "Graph"
		}
		return "Services"
	case 2, 4:
		return operatorViewLabel(m.journey)
	}
	return ""
}

func (m operatorModel) l1LinkState() stackLinkState {
	if m.errorText != "" {
		return stackLinkOffline
	}
	if m.discovery == nil {
		return stackLinkConnecting
	}
	if m.loading || !m.pageSelectionCurrent() {
		return stackLinkConnecting
	}
	return stackLinkLive
}

func (m operatorModel) navigationFooterHints(includePalette bool) []ui.FooterHint {
	hints := []ui.FooterHint{}
	seen := map[string]bool{}
	add := func(hint ui.FooterHint) {
		key := hint.Key + "\x00" + hint.Label
		if hint.Key == "" && hint.Label == "" || seen[key] {
			return
		}
		seen[key] = true
		hints = append(hints, hint)
	}
	for _, group := range strings.Split(m.navigationFooter(), " · ") {
		group = strings.TrimSpace(group)
		if group == "" {
			continue
		}
		if at := strings.Index(group, " "); at > 0 {
			add(ui.FooterHint{Key: group[:at], Label: strings.TrimSpace(group[at+1:])})
		} else {
			add(ui.FooterHint{Label: group})
		}
	}
	if includePalette {
		add(ui.FooterHint{Key: ":", Label: "palette"})
	}
	return hints
}

func (m operatorModel) l1FooterHints(link stackLinkState) ([]ui.FooterHint, *ui.FooterHint) {
	if m.railFocused && m.navigationLevel() == 1 {
		return m.navigationFooterHints(true), stackHelpHint()
	}
	if link != stackLinkLive {
		return []ui.FooterHint{
			{Key: "F5", Label: "retry"},
			{Key: ",", Label: "settings"},
			{Key: ":", Label: "palette"},
			{Key: "q", Label: "quit"},
		}, stackHelpHint()
	}
	hints := []ui.FooterHint{}
	var filterHint, tabHint *ui.FooterHint
	for _, hint := range m.navigationFooterHints(false) {
		if hint.Key == "↑/↓" && hint.Label == "rows" {
			continue
		}
		if hint.Key == "," && hint.Label == "Settings" {
			continue
		}
		if hint.Key == "F5/Ctrl+R" && hint.Label == "refresh" {
			continue
		}
		if hint.Key == "/" && hint.Label == "Filter list" {
			copy := hint
			filterHint = &copy
			continue
		}
		if hint.Key == "Tab" && hint.Label == "panels" {
			copy := hint
			tabHint = &copy
			continue
		}
		hints = append(hints, hint)
	}
	if filterHint != nil {
		hints = append(hints, *filterHint)
	}
	if tabHint != nil {
		hints = append(hints, *tabHint)
	}
	hints = append(hints, ui.FooterHint{Key: ":", Label: "palette"})
	return hints, stackHelpHint()
}

func (m operatorModel) renderL1Frame(rootLabel, subLabel, topTitle string, link stackLinkState, content []string, separators map[int]ui.ServiceSeparator, topRightFocused bool, hints []ui.FooterHint, help *ui.FooterHint, notice []string) string {
	if m.railFocused && m.navigationLevel() == 1 {
		hints, help = m.l1FooterHints(link)
	}
	w, h := max(1, m.width), max(1, m.height)
	theme := operatorUITheme()
	railWidth := l1RailWidthFor(w)
	frame := ui.ServiceScreen{
		Width:           w,
		Height:          h,
		Theme:           theme,
		Header:          m.l1Header(w, rootLabel, subLabel, link),
		TopLeft:         "Views",
		TopRight:        topTitle,
		TopLeftFocused:  m.railFocused,
		TopRightFocused: !m.railFocused && topRightFocused,
		Rail:            m.l1RailItems(),
		RailWidth:       railWidth,
		RailPlain:       true,
		Content:         content,
		Separators:      separators,
		FooterHints:     hints,
		FooterHelpHint:  help,
		FooterInset:     1,
	}
	if len(notice) > 0 {
		frame.Notice = notice
	}
	return m.renderScreen(ui.Screen{LiteralBody: true, Body: frame.Content, Service: &frame})
}

func (m operatorModel) l1WrappedNotice(text string, style lipgloss.Style, width int) []string {
	out := []string{}
	for _, line := range wrapPlainWords(operatorText(text), max(1, width-1)) {
		out = append(out, operatorRender(style, " "+line))
	}
	return out
}

func (m operatorModel) l1NoticeLines(width int) []string {
	out := []string{}
	warn := operatorPlainStyle.Foreground(operatorAmber)
	errStyle := operatorPlainStyle.Foreground(operatorCoral)
	if m.errorText != "" {
		out = append(out, m.l1WrappedNotice("Error: "+m.errorText, errStyle, width)...)
	}
	if m.warning != "" {
		out = append(out, m.l1WrappedNotice(m.warningLineText(), warn, width)...)
	}
	if m.approvalNotice != "" {
		out = append(out, m.l1WrappedNotice("Approval: "+m.approvalNotice, operatorPlainStyle.Foreground(operatorGreen), width)...)
	}
	if m.custodyWarning != "" {
		out = append(out, m.l1WrappedNotice("Storage custody: "+m.custodyWarning, warn, width)...)
	}
	if m.terminalRefreshWarning != "" {
		out = append(out, m.l1WrappedNotice("Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.", warn, width)...)
	}
	for _, field := range m.fieldErrors {
		out = append(out, m.l1WrappedNotice(field.Selector+": "+api.OperatorMessage(field.Code), errStyle, width)...)
	}
	if status, unavailable := m.formStatus(); status != "" {
		style := operatorPlainStyle.Foreground(operatorMuted)
		if unavailable {
			style = warn
		}
		out = append(out, m.l1WrappedNotice(status, style, width)...)
	}
	return out
}

func (m operatorModel) l1OperationLines(width int) []string {
	if m.operation == nil {
		return nil
	}
	op := m.operation.Operation
	out := []string{}
	out = append(out, m.l1WrappedNotice("Operation "+op.OperationID, operatorPlainStyle, width)...)
	out = append(out, m.l1WrappedNotice("  "+op.ActionID+" "+op.Status+"/"+op.Phase, operatorPlainStyle, width)...)
	out = append(out, m.l1WrappedNotice("Targets: "+strings.Join(op.Targets, ", "), operatorPlainStyle, width)...)
	if m.operation.Result != nil {
		out = append(out, m.l1WrappedNotice(m.operation.Result.Summary, operatorPlainStyle, width)...)
	}
	return out
}

func (m operatorModel) l1CalmStateLines(label string, width int, includeConnection bool) []l1CenteredLine {
	lines := []l1CenteredLine{}
	titleStyle := operatorPlainStyle.Bold(true)
	mutedStyle := operatorPlainStyle.Foreground(operatorMuted)
	errorStyle := operatorPlainStyle.Foreground(operatorCoral)
	warnStyle := operatorPlainStyle.Foreground(operatorAmber)
	if includeConnection {
		lines = append(lines, m.l1ConnectingLines(stackLinkConnecting, width, nil)...)
	}
	if m.loading {
		lines = append(lines, l1CenteredLine{Text: "Loading " + label + "…", Style: titleStyle})
	}
	if !m.pageSelectionCurrent() {
		lines = append(lines, l1CenteredLine{Text: "No read loaded for this selection.", Style: mutedStyle})
	}
	appendWrapped := func(text string, style lipgloss.Style) {
		for _, line := range wrapPlainWords(operatorText(text), max(1, width-2)) {
			lines = append(lines, l1CenteredLine{Text: line, Style: style})
		}
	}
	if m.errorText != "" {
		appendWrapped(m.errorText, errorStyle)
	}
	if m.warning != "" {
		appendWrapped(m.warningLineText(), warnStyle)
	}
	if m.custodyWarning != "" {
		appendWrapped("Storage custody: "+m.custodyWarning, warnStyle)
	}
	if m.terminalRefreshWarning != "" {
		appendWrapped("Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.", warnStyle)
	}
	for _, field := range m.fieldErrors {
		appendWrapped(field.Selector+": "+api.OperatorMessage(field.Code), errorStyle)
	}
	for _, line := range m.l1OperationLines(width) {
		appendWrapped(strings.TrimSpace(ansi.Strip(line)), operatorPlainStyle)
	}
	if len(lines) == 0 {
		if status := m.snapshotStatus(); status != "" {
			appendWrapped(status, mutedStyle)
		}
	}
	return lines
}

func (m operatorModel) operatorL1ListView() string {
	w, h := max(1, m.width), max(1, m.height)
	_, contentWidth, innerHeight := m.l1Dimensions(w, h)
	root := m.l1RootLabel()
	sub := m.l1SubviewLabel()
	title := sub
	if title == "" {
		title = root
	}
	link := m.l1LinkState()
	hints, help := m.l1FooterHints(link)
	if m.securityTrustAvailableView() {
		return m.operatorSecurityTrustView()
	}

	if m.discovery == nil {
		lines := m.l1ConnectingLines(stackLinkConnecting, contentWidth, nil)
		lines = append(lines, m.l1ExtraCenteredLines(contentWidth)...)
		content := m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame(root, sub, title, link, content, nil, false, hints, help, nil)
	}
	rows := m.displayRows()
	if m.loading || !m.pageSelectionCurrent() || m.observationDisplayBlocked() || len(rows) == 0 {
		lines := m.l1CalmStateLines(title, contentWidth, false)
		if len(rows) == 0 && m.pageSelectionCurrent() && !m.loading && m.errorText == "" && !m.observationDisplayBlocked() {
			mutedStyle := operatorPlainStyle.Foreground(operatorMuted)
			lines = append(lines, l1CenteredLine{Text: "No rows to display.", Style: mutedStyle})
			if status := m.snapshotStatus(); status != "" {
				for _, line := range wrapPlainWords(operatorText(status), max(1, contentWidth-2)) {
					lines = append(lines, l1CenteredLine{Text: line, Style: mutedStyle})
				}
			}
		}
		if len(lines) == 0 {
			lines = append(lines, l1CenteredLine{Text: "No rows to display.", Style: operatorPlainStyle.Foreground(operatorMuted)})
		}
		content := m.l1CenteredRows(contentWidth, innerHeight, lines)
		return m.renderL1Frame(root, sub, title, link, content, nil, false, hints, help, nil)
	}

	body := append([]string{}, m.l1NoticeLines(contentWidth)...)
	body = append(body, m.l1OperationLines(contentWidth)...)
	if snapshotLine := m.l1SnapshotLine(contentWidth); snapshotLine != "" {
		body = append(body, snapshotLine)
	}
	rowSource := m
	rowSource.width = max(contentWidth+6, 20)
	if heading := rowSource.structuredRowsHeading(); heading != "" && len(rows) > 0 {
		line := heading
		if !strings.HasPrefix(line, "  ") {
			line = "  " + line
		}
		for _, wrapped := range wrapPlainWords(operatorText(line), contentWidth) {
			body = append(body, operatorRender(operatorPlainStyle.Foreground(operatorMuted).Bold(true), wrapped))
		}
	}
	available := max(0, innerHeight-len(body))
	allLines := []string{}
	rowStarts := make([]int, len(rows))
	for i := range rows {
		rowStarts[i] = len(allLines)
		prefix := "  "
		style := operatorPlainStyle
		if i == m.row && m.focus == 1 && !m.railFocused {
			prefix = "> "
			style = operatorPlainStyle.Background(operatorFocusBG)
		}
		text := prefix + rowSource.presentRow(i, rows[i])
		wrapped := wrapPlainWords(operatorText(text), contentWidth)
		for j, line := range wrapped {
			if j > 0 {
				line = "  " + line
				if ansi.StringWidth(line) > contentWidth {
					line = ansi.Truncate(line, contentWidth, "…")
				}
			}
			allLines = append(allLines, stackPlainLine(style, line, contentWidth))
		}
	}
	startLine := 0
	if len(allLines) > available && available > 0 {
		selected := 0
		if m.row >= 0 && m.row < len(rowStarts) {
			selected = rowStarts[m.row]
		}
		if selected >= available {
			startLine = min(selected, max(0, len(allLines)-available))
		}
		if startLine+available > len(allLines) {
			startLine = max(0, len(allLines)-available)
		}
	}
	endLine := min(len(allLines), startLine+available)
	body = append(body, allLines[startLine:endLine]...)
	if m.nextCursor() != nil {
		extra := "More rows: n. Current view is incomplete."
		if len(body) < innerHeight {
			body = append(body, m.l1WrappedNotice(extra, operatorPlainStyle.Foreground(operatorMuted), contentWidth)...)
		}
	}
	for len(body) < innerHeight {
		body = append(body, operatorRender(operatorPlainStyle, strings.Repeat(" ", contentWidth)))
	}
	if len(body) > innerHeight {
		body = body[:innerHeight]
	}
	return m.renderL1Frame(root, sub, title, link, body, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
}

func (m operatorModel) l1ExtraCenteredLines(width int) []l1CenteredLine {
	out := []l1CenteredLine{}
	warn := operatorPlainStyle.Foreground(operatorAmber)
	errStyle := operatorPlainStyle.Foreground(operatorCoral)
	add := func(text string, style lipgloss.Style) {
		for _, line := range wrapPlainWords(operatorText(text), max(1, width-2)) {
			out = append(out, l1CenteredLine{Text: line, Style: style})
		}
	}
	if m.warning != "" {
		add(m.warningLineText(), warn)
	}
	if m.custodyWarning != "" {
		add("Storage custody: "+m.custodyWarning, warn)
	}
	if m.terminalRefreshWarning != "" {
		add("Original service refresh failed: "+m.terminalRefreshWarning+"; use read refresh to retry.", warn)
	}
	for _, field := range m.fieldErrors {
		add(field.Selector+": "+api.OperatorMessage(field.Code), errStyle)
	}
	if m.operation != nil {
		op := m.operation.Operation
		add("Operation "+op.OperationID, operatorPlainStyle)
		add("  "+op.ActionID+" "+op.Status+"/"+op.Phase, operatorPlainStyle)
		add("Targets: "+strings.Join(op.Targets, ", "), operatorPlainStyle)
		if m.operation.Result != nil {
			add(m.operation.Result.Summary, operatorPlainStyle)
		}
	}
	return out
}
