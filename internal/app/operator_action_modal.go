package app

import (
	"strings"

	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

func (m operatorModel) usesActionModal() bool {
	active := m.navigationTask() || m.fleetRestart != nil && m.fleetRestart.AwaitingStart && m.fleetRestart.StartID == "" && m.operation == nil
	return m.navigationLevel() == 3 && active && !m.draft.Sent && !m.draft.Retired && (m.serviceShortcutAction != "" || m.journey == "fleet" && m.fleetShortcutAction != "")
}
func (m operatorModel) actionModalView() string {
	w, h := max(1, m.width), max(1, m.height)
	width := max(20, min(100, m.width-4))
	if m.serviceTaskFrameActive() {
		width = max(2, min(width, m.serviceContentPaneWidth()))
	}
	if m.service == "" {
		_, contentWidth, _ := m.l1Dimensions(w, h)
		width = max(2, min(width, contentWidth))
	}
	inner := max(1, width-2)
	layout := m
	layout.width = inner
	title := serviceShortcutLabel(m.serviceShortcutAction)
	if m.serviceShortcutAction == "" {
		title = serviceActionTitle(m.draft.Action)
	}
	if m.journey == "fleet" {
		title = fleetActionLabel(m.fleetShortcutAction, false)
		if m.fleetRestart != nil {
			title = "Restart all · " + title
		}
	}
	if title == "" {
		title = "Action"
	}
	content := []string{}
	pinned := []int{}
	critical := func(text string) {
		for _, row := range operatorReviewWrap(text, inner) {
			pinned = append(pinned, len(content))
			content = append(content, row)
		}
	}
	waiting := m.loading || m.queuedServiceShortcutRead()
	if waiting {
		critical("Reading Core availability and preview…")
	}
	if m.warning != "" {
		critical(m.warning)
	}
	if m.errorText != "" {
		critical("Error: " + m.errorText)
	}
	if m.custodyWarning != "" {
		critical("Storage custody: " + m.custodyWarning)
	}
	statusRows := append([]string(nil), content...)
	statusPinned := append([]int(nil), pinned...)
	editor := -1
	if m.draft.Preview != nil {
		preview := m.draft.Preview
		if preview.Confirmation.PhraseKey != nil {
			critical("Confirmation phrase:")
			critical(*preview.Confirmation.PhraseKey)
		}
		critical("Confirmation expires: " + preview.ExpiresAt)
		editor = len(content)
		layout.draft.Selector = "Type confirmation"
		critical(layout.editorLine())
		reviewLayout := layout
		reviewLayout.width = inner + 4
		review := reviewLayout.previewRows()
		if m.draft.PreviewReview {
			content = append(statusRows, review...)
			pinned = statusPinned
			editor = len(statusRows) + min(max(0, m.draft.PreviewOffset), max(0, len(review)-1))
		} else {
			for _, target := range preview.Targets {
				content = append(content, operatorReviewWrap("Target: "+target, inner)...)
			}
			for _, effect := range preview.Effects {
				content = append(content, operatorReviewWrap("Effect: "+effect, inner)...)
			}
			content = append(content, "Alt+PgUp/PgDn review · Alt+Home confirmation")
		}
	} else if !waiting && m.warning == "" && m.errorText == "" {
		critical("Core has not admitted an executable preview.")
	}
	if m.serviceTaskFrameActive() {
		paneWidth := max(2, m.serviceContentPaneWidth())
		available := max(2, m.height-4)
		height := min(available, max(3, len(content)+2))
		rows := operatorViewport(content, max(1, height-2), max(0, editor), pinned)
		modal := ui.Modal(title, rows, width, height, operatorUITheme())
		left := max(0, (paneWidth-width)/2)
		for i := range modal {
			modal[i] = strings.Repeat(" ", left) + modal[i]
		}
		body := make([]string, max(0, (available-height)/2))
		body = append(body, modal...)
		frame := m.serviceFrame()
		return m.renderScreen(ui.Screen{Body: body, Service: &frame})
	}
	if m.service == "" {
		_, contentWidth, innerHeight := m.l1Dimensions(w, h)
		available := max(2, innerHeight)
		height := min(available, max(3, len(content)+2))
		rows := operatorViewport(content, max(1, height-2), max(0, editor), pinned)
		modal := ui.Modal(title, rows, width, height, operatorUITheme())
		left := max(0, (contentWidth-width)/2)
		for i := range modal {
			modal[i] = strings.Repeat(" ", left) + modal[i]
		}
		body := make([]string, max(0, (innerHeight-height)/2))
		body = append(body, modal...)
		for len(body) < innerHeight {
			body = append(body, "")
		}
		root := m.l1RootLabel()
		sub := m.l1SubviewLabel()
		topTitle := sub
		if topTitle == "" {
			topTitle = root
		}
		link := m.l1LinkState()
		hints, help := m.l1FooterHints(link)
		return m.renderL1Frame(root, sub, topTitle, link, body, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
	}
	context, global := m.overlayFooterParts()
	framed := m.width >= 40 && m.height >= 4
	available := max(2, m.height-2-len(context)-len(global))
	if framed {
		available = max(2, m.overlayContentHeight())
	}
	height := min(available, max(3, len(content)+2))
	rows := operatorViewport(content, max(1, height-2), max(0, editor), pinned)
	modal := ui.Modal(title, rows, width, height, operatorUITheme())
	left := max(0, (m.width-width)/2)
	for i := range modal {
		modal[i] = strings.Repeat(" ", left) + modal[i]
	}
	body := make([]string, max(0, (available-height)/2))
	body = append(body, modal...)
	if framed {
		frameWidth := max(1, m.width)
		root, sub := m.overlayHeaderParts()
		frame := ui.ServiceScreen{
			Width:           frameWidth,
			Height:          max(1, m.height),
			Theme:           operatorUITheme(),
			Header:          m.l1Header(frameWidth, root, sub, m.l1LinkState()),
			TopLeft:         "Views",
			TopRight:        title,
			TopLeftFocused:  false,
			TopRightFocused: true,
			Rail:            m.persistentRailItems(),
			RailWidth:       l1RailWidthFor(frameWidth),
			RailPlain:       true,
			Content:         boundedScreenRows(body, m.overlayBodyWidth()),
			FooterHints:     m.overlayFooterHints(),
			FooterInset:     1,
		}
		return m.renderScreen(ui.Screen{LiteralBody: true, Body: frame.Content, Service: &frame})
	}
	return m.renderScreen(ui.Screen{Header: m.operatorConnectionHeader(m.width), Breadcrumb: m.navigationBreadcrumb(), Body: body, ContextFooter: context, GlobalFooter: global})
}
