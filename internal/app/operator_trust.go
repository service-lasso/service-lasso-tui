package app

import (
	"context"
	"strconv"
	"strings"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

type operatorSecurityRead struct {
	Page         api.OperatorPage[api.OperatorSecurityRow]
	Trust        *api.TrustCertificatesResult
	TrustPending bool
}

type operatorDetailRead struct {
	Detail       api.OperatorDetail
	Trust        *api.TrustServicesResult
	TrustPending bool
}

type operatorFleetRead struct {
	Fleet        api.OperatorFleetAvailability
	Trust        *api.TrustServicesResult
	TrustPending bool
}

type operatorTrustLoaded struct {
	Epoch        uint64
	Binding      api.OperatorContext
	Certificates *api.TrustCertificatesResult
	Services     *api.TrustServicesResult
}

type operatorApprovalModal struct {
	ServiceID     string
	PublisherID   string
	PublisherName string
	Fingerprint   string
	ExpiresAt     string
	Sequence      uint64
	Submitting    bool
	Error         string
}

type operatorTrustApproved struct {
	Epoch     uint64
	Binding   api.OperatorContext
	Sequence  uint64
	ServiceID string
	Status    api.ServiceTrustStatus
	Err       error
}

func readTrustCertificates(ctx context.Context, client *api.Client) *api.TrustCertificatesResult {
	if client == nil {
		return &api.TrustCertificatesResult{Available: false}
	}
	result, err := client.GetTrustCertificates(ctx)
	if err != nil {
		return &api.TrustCertificatesResult{Available: false}
	}
	return &result
}

func readTrustServices(ctx context.Context, client *api.Client) *api.TrustServicesResult {
	if client == nil {
		return &api.TrustServicesResult{Available: false, Services: map[string]api.ServiceTrustStatus{}}
	}
	result, err := client.GetTrustServices(ctx)
	if err != nil {
		return &api.TrustServicesResult{Available: false, Services: map[string]api.ServiceTrustStatus{}}
	}
	return &result
}

func (m *operatorModel) applyTrustCertificates(result *api.TrustCertificatesResult) {
	if result == nil {
		return
	}
	m.trustCertificatesAvailable = result.Available
	if !result.Available {
		m.trustCertificates = nil
		m.trustCertificateIndex = 0
		return
	}
	m.trustCertificates = append([]api.TrustCertificate(nil), result.Certificates...)
	if m.trustCertificateIndex < 0 {
		m.trustCertificateIndex = 0
	}
	if m.trustCertificateIndex >= len(m.trustCertificates) {
		m.trustCertificateIndex = max(0, len(m.trustCertificates)-1)
	}
}

func (m *operatorModel) applyTrustServices(result *api.TrustServicesResult) {
	if result == nil {
		return
	}
	m.trustServicesAvailable = result.Available
	if !result.Available {
		m.serviceTrust = nil
		return
	}
	next := make(map[string]api.ServiceTrustStatus, len(result.Services))
	for serviceID, status := range result.Services {
		next[serviceID] = status
	}
	m.serviceTrust = next
}

func (m operatorModel) trustFollowUpCommand(message tea.Msg) tea.Cmd {
	if m.client == nil || m.ctx == nil {
		return nil
	}
	loaded, ok := message.(operatorLoaded)
	if !ok {
		if observed, observedOK := message.(operatorObserved); observedOK {
			loaded, ok = observed.Loaded, true
		}
	}
	if !ok || loaded.Err != nil || !m.current(loaded.Ticket) {
		return nil
	}
	pending, certificates := false, false
	switch data := loaded.Data.(type) {
	case operatorOverviewRead:
		pending = data.TrustPending
	case operatorDetailRead:
		pending = data.TrustPending
	case operatorFleetRead:
		pending = data.TrustPending
	case operatorDependencyDetail:
		pending = data.TrustPending
	case operatorSecurityRead:
		pending = data.TrustPending
		certificates = true
	}
	if !pending {
		return nil
	}
	client, ctx := m.client, m.ctx
	epoch, binding := loaded.Ticket.Connection, loaded.Ticket.Binding
	if certificates {
		return func() tea.Msg {
			return operatorTrustLoaded{Epoch: epoch, Binding: binding, Certificates: readTrustCertificates(ctx, client)}
		}
	}
	return func() tea.Msg {
		return operatorTrustLoaded{Epoch: epoch, Binding: binding, Services: readTrustServices(ctx, client)}
	}
}

func (m operatorModel) trustNow() time.Time {
	if m.trustClock != nil {
		return m.trustClock()
	}
	if m.observationClock != nil {
		return m.observationClock()
	}
	return time.Now()
}

func approvalStatusLabel(status string) (string, string) {
	switch strings.ToLower(strings.TrimSpace(status)) {
	case "awaiting_approval":
		return "Awaiting Approval", "warn"
	case "approved":
		return "Approved", "ok"
	case "insecure_override":
		return "Insecure", "warn"
	case "revoked":
		return "Revoked", "danger"
	case "expired":
		return "Expired", "danger"
	}
	return "", ""
}

func approvalToneColor(tone string) lipgloss.Color {
	switch tone {
	case "ok":
		return operatorGreen
	case "warn":
		return operatorAmber
	case "danger":
		return operatorCoral
	}
	return operatorMuted
}

func expiryStatusColor(status string) lipgloss.Color {
	switch status {
	case "valid":
		return operatorGreen
	case "expiring_soon":
		return operatorAmber
	case "expired":
		return operatorCoral
	}
	return operatorMuted
}

func effectiveTrustStatusColor(status string) lipgloss.Color {
	switch status {
	case "Active":
		return operatorGreen
	case "Revoked", "Expired":
		return operatorCoral
	}
	return operatorMuted
}

func (m operatorModel) serviceTrustStatus(serviceID string) (api.ServiceTrustStatus, bool) {
	if serviceID == "" || m.serviceTrust == nil {
		return api.ServiceTrustStatus{}, false
	}
	status, ok := m.serviceTrust[serviceID]
	if !ok {
		return api.ServiceTrustStatus{}, false
	}
	if status.ServiceID == "" {
		status.ServiceID = serviceID
	}
	return status, true
}

func (m operatorModel) serviceApprovalDisplay(serviceID string) (string, string, bool) {
	status, ok := m.serviceTrustStatus(serviceID)
	if !ok {
		return "", "", false
	}
	label, tone := approvalStatusLabel(status.ApprovalStatus)
	if label == "" {
		return "", "", false
	}
	return label, tone, true
}

func (m operatorModel) securityTrustAvailableView() bool {
	return m.journey == "security" && m.navigationLevel() == 1 &&
		m.trustCertificatesAvailable && len(m.trustCertificates) > 0
}

func (m operatorModel) securityTrustNavigationActive() bool {
	return m.securityTrustAvailableView() && m.focus == 1 && !m.railFocused
}

func (m *operatorModel) moveTrustCertificate(key string) {
	if len(m.trustCertificates) == 0 {
		m.trustCertificateIndex = 0
		return
	}
	last := len(m.trustCertificates) - 1
	switch key {
	case "up", "k":
		if m.trustCertificateIndex > 0 {
			m.trustCertificateIndex--
		}
	case "down", "j":
		if m.trustCertificateIndex < last {
			m.trustCertificateIndex++
		}
	case "home":
		m.trustCertificateIndex = 0
	case "end":
		m.trustCertificateIndex = last
	case "pgup":
		m.trustCertificateIndex = max(0, m.trustCertificateIndex-5)
	case "pgdown":
		m.trustCertificateIndex = min(last, m.trustCertificateIndex+5)
	}
}

func (m operatorModel) selectedTrustCertificate() (api.TrustCertificate, bool) {
	if len(m.trustCertificates) == 0 {
		return api.TrustCertificate{}, false
	}
	index := max(0, min(m.trustCertificateIndex, len(m.trustCertificates)-1))
	return m.trustCertificates[index], true
}

func trustCertificateName(cert api.TrustCertificate) string {
	if name := strings.TrimSpace(operatorText(cert.Name)); name != "" {
		return name
	}
	if publisher := strings.TrimSpace(operatorText(cert.PublisherID)); publisher != "" {
		return publisher
	}
	if id := strings.TrimSpace(operatorText(cert.ID)); id != "" {
		return id
	}
	return "Unnamed certificate"
}

func trustValueOrUnknown(value string) string {
	if trimmed := strings.TrimSpace(operatorText(value)); trimmed != "" {
		return trimmed
	}
	return "Unknown"
}

func trustPadStyled(text string, width int, style lipgloss.Style) string {
	if width <= 0 {
		return ""
	}
	plain := operatorText(text)
	truncated := ansi.Truncate(plain, width, "…")
	padding := strings.Repeat(" ", max(0, width-ansi.StringWidth(truncated)))
	return operatorRender(style, truncated+padding)
}

type securityTrustColumns struct {
	name, kind, fingerprint, expiry, status int
}

func securityTrustColumnsFor(width int) securityTrustColumns {
	available := max(20, width-2)
	cols := securityTrustColumns{kind: 9, fingerprint: 12, expiry: 15, status: 9}
	fixed := cols.kind + cols.fingerprint + cols.expiry + cols.status + 4
	if available-fixed < 8 {
		deficit := 8 - (available - fixed)
		for deficit > 0 {
			switch {
			case cols.fingerprint > 8:
				cols.fingerprint--
			case cols.expiry > 10:
				cols.expiry--
			case cols.kind > 6:
				cols.kind--
			case cols.status > 6:
				cols.status--
			default:
				deficit = 0
				continue
			}
			deficit--
		}
		fixed = cols.kind + cols.fingerprint + cols.expiry + cols.status + 4
	}
	cols.name = max(8, available-fixed)
	return cols
}

func (m operatorModel) securityTrustTable(width int) []string {
	cols := securityTrustColumnsFor(width)
	headerStyle := operatorPlainStyle.Foreground(operatorMuted).Bold(true)
	lines := []string{
		operatorRender(operatorPlainStyle, "  ") +
			trustPadStyled("NAME / PUBLISHER", cols.name, headerStyle) + " " +
			trustPadStyled("KIND", cols.kind, headerStyle) + " " +
			trustPadStyled("FINGERPRINT", cols.fingerprint, headerStyle) + " " +
			trustPadStyled("EXPIRY", cols.expiry, headerStyle) + " " +
			trustPadStyled("STATUS", cols.status, headerStyle),
	}
	now := m.trustNow()
	for index, cert := range m.trustCertificates {
		selected := index == m.trustCertificateIndex && m.focus == 1 && !m.railFocused
		prefix := "  "
		base := operatorPlainStyle
		if selected {
			prefix = "> "
			base = operatorPlainStyle.Background(operatorFocusBG)
		}
		expiry := api.EvaluateCertificateExpiry(cert.ExpiresAt, now)
		status := api.EffectiveTrustStatus(cert, now)
		expiryStyle := base.Foreground(expiryStatusColor(expiry.Status))
		statusStyle := base.Foreground(effectiveTrustStatusColor(status))
		line := operatorRender(base, prefix) +
			trustPadStyled(trustCertificateName(cert), cols.name, base) + " " +
			trustPadStyled(cert.Kind, cols.kind, base) + " " +
			trustPadStyled(cert.ShortFingerprint(), cols.fingerprint, base) + " " +
			trustPadStyled(expiry.Label, cols.expiry, expiryStyle) + " " +
			trustPadStyled(status, cols.status, statusStyle)
		lines = append(lines, line)
	}
	return lines
}

func (m operatorModel) certificateInspectorLines(width int) []string {
	cert, ok := m.selectedTrustCertificate()
	if !ok {
		return []string{"No certificate selected."}
	}
	now := m.trustNow()
	expiry := api.EvaluateCertificateExpiry(cert.ExpiresAt, now)
	status := api.EffectiveTrustStatus(cert, now)
	scope := "Not reported"
	if len(cert.Scope) > 0 {
		values := make([]string, 0, len(cert.Scope))
		for _, value := range cert.Scope {
			if text := strings.TrimSpace(operatorText(value)); text != "" {
				values = append(values, text)
			}
		}
		if len(values) > 0 {
			scope = strings.Join(values, ", ")
		}
	}
	approval := trustValueOrUnknown(cert.ApprovalMethod)
	lines := []string{
		"Certificate: " + trustCertificateName(cert),
		"Kind: " + trustValueOrUnknown(cert.Kind) + " · Effective status: " + status,
		"Full fingerprint: " + trustValueOrUnknown(cert.Fingerprint),
		"Scope: " + scope,
		"Valid from: " + trustValueOrUnknown(cert.ValidFrom),
		"Expiry: " + trustValueOrUnknown(cert.ExpiresAt) + " · " + expiry.Label,
		"Days remaining: " + strconv.Itoa(expiry.DaysRemaining),
		"Approval method: " + approval,
	}
	if publisher := strings.TrimSpace(operatorText(cert.PublisherID)); publisher != "" {
		lines = append(lines, "Publisher: "+publisher)
	}
	wrapped := make([]string, 0, len(lines))
	limit := max(1, width-2)
	for _, line := range lines {
		for _, part := range wrapPlainWords(line, limit) {
			wrapped = append(wrapped, operatorRender(operatorPlainStyle, "  "+part))
		}
	}
	return wrapped
}

func (m operatorModel) operatorSecurityTrustView() string {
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
	body := append([]string{}, m.l1NoticeLines(contentWidth)...)
	body = append(body, m.l1OperationLines(contentWidth)...)
	if snapshotLine := m.l1SnapshotLine(contentWidth); snapshotLine != "" {
		body = append(body, snapshotLine)
	}
	body = append(body, operatorRender(operatorPlainStyle.Foreground(operatorMuted).Bold(true), "  Trust & Certificates"))
	body = append(body, m.securityTrustTable(contentWidth)...)
	body = append(body, "")
	body = append(body, operatorRender(operatorPlainStyle.Foreground(operatorMuted).Bold(true), "  Certificate inspector"))
	body = append(body, m.certificateInspectorLines(contentWidth)...)
	if len(m.security.Rows) > 0 {
		body = append(body, "")
		body = append(body, operatorRender(operatorPlainStyle.Foreground(operatorMuted).Bold(true), "  Security projection"))
		for _, line := range m.securityTableRows(m.security.Rows) {
			body = append(body, operatorRender(operatorPlainStyle, "  "+line))
		}
	}
	if len(body) > innerHeight {
		body = body[:innerHeight]
	}
	return m.renderL1Frame(root, sub, title, link, body, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
}

func (m operatorModel) approveTarget() (string, api.ServiceTrustStatus, bool) {
	if m.focus != 1 || m.railFocused || m.loading || m.approvalModal != nil ||
		m.helpOpen || m.settingsOpen || m.palette != nil || m.discardQuitReview ||
		m.navigationTask() || m.navigationTaskOpen || m.mutationBlocked() ||
		m.draft.Dirty || m.draft.Preview != nil || m.draft.Sent || m.draft.Retired {
		return "", api.ServiceTrustStatus{}, false
	}
	var serviceID string
	switch {
	case m.navigationLevel() == 1 && m.journey == "overview":
		if !m.stackServiceOpenAvailable() {
			return "", api.ServiceTrustStatus{}, false
		}
		rows := m.overviewServices()
		serviceID = rows[m.row].ServiceID
	case m.navigationLevel() == 2 && m.service != "":
		if !m.pageSelectionCurrent() || m.formReadFailed() {
			return "", api.ServiceTrustStatus{}, false
		}
		serviceID = m.service
	default:
		return "", api.ServiceTrustStatus{}, false
	}
	status, ok := m.serviceTrustStatus(serviceID)
	if !ok || status.ApprovalStatus != "awaiting_approval" {
		return "", api.ServiceTrustStatus{}, false
	}
	return serviceID, status, true
}

func (m operatorModel) approveShortcutAvailable() bool {
	_, _, ok := m.approveTarget()
	return ok
}

func (m *operatorModel) openApprovalModal() tea.Cmd {
	serviceID, status, ok := m.approveTarget()
	if !ok {
		return nil
	}
	m.approvalSequence++
	m.approvalNotice = ""
	m.approvalModal = &operatorApprovalModal{
		ServiceID:     serviceID,
		PublisherID:   status.PublisherID,
		PublisherName: status.PublisherName,
		Fingerprint:   status.Fingerprint,
		ExpiresAt:     status.CertExpiresAt,
		Sequence:      m.approvalSequence,
	}
	return nil
}

func (m *operatorModel) approvalModalKey(msg tea.KeyMsg) tea.Cmd {
	modal := m.approvalModal
	if modal == nil {
		return nil
	}
	if msg.Type == tea.KeyCtrlC {
		m.stopLogFollow()
		m.invalidate()
		return tea.Quit
	}
	if modal.Submitting {
		return nil
	}
	switch {
	case msg.Type == tea.KeyEsc || msg.String() == "n" || msg.String() == "N":
		m.approvalModal = nil
		return nil
	case msg.Type == tea.KeyEnter || msg.String() == "y" || msg.String() == "Y":
		return m.confirmApprovalModal()
	}
	return nil
}

func (m *operatorModel) confirmApprovalModal() tea.Cmd {
	modal := m.approvalModal
	if modal == nil || modal.Submitting {
		return nil
	}
	if m.client == nil || m.ctx == nil {
		modal.Error = "Core connection unavailable."
		return nil
	}
	modal.Submitting = true
	modal.Error = ""
	client, ctx := m.client, m.ctx
	serviceID := modal.ServiceID
	sequence := modal.Sequence
	epoch, binding := m.epoch, m.binding
	request := api.ApproveTrustServiceRequest{PublisherID: modal.PublisherID, Fingerprint: modal.Fingerprint}
	return func() tea.Msg {
		status, err := client.ApproveTrustService(ctx, serviceID, request)
		return operatorTrustApproved{Epoch: epoch, Binding: binding, Sequence: sequence, ServiceID: serviceID, Status: status, Err: err}
	}
}

func (m *operatorModel) acceptTrustApproval(msg operatorTrustApproved) (tea.Model, tea.Cmd) {
	if msg.Epoch != m.epoch || msg.Binding != m.binding {
		return *m, nil
	}
	modal := m.approvalModal
	if modal == nil || modal.Sequence != msg.Sequence {
		return *m, nil
	}
	modal.Submitting = false
	if msg.Err != nil {
		text := api.SafeError(msg.Err)
		modal.Error = "Approval failed: " + text
		m.warning = "Approval failed: " + text
		return *m, nil
	}
	if msg.Status.ApprovalStatus != "approved" {
		message := "Approval failed: Core did not confirm approval."
		modal.Error = message
		m.warning = message
		return *m, nil
	}
	merged := m.serviceTrust[msg.ServiceID]
	merged.ServiceID = msg.ServiceID
	merged.ApprovalStatus = "approved"
	if msg.Status.PublisherID != "" {
		merged.PublisherID = msg.Status.PublisherID
	}
	if msg.Status.PublisherName != "" {
		merged.PublisherName = msg.Status.PublisherName
	}
	if msg.Status.Fingerprint != "" {
		merged.Fingerprint = msg.Status.Fingerprint
	}
	if msg.Status.CertExpiresAt != "" {
		merged.CertExpiresAt = msg.Status.CertExpiresAt
	}
	if msg.Status.AllowInsecureExecution {
		merged.AllowInsecureExecution = true
	}
	if msg.Status.AllowInsecureUpdates {
		merged.AllowInsecureUpdates = true
	}
	if msg.Status.Reason != "" {
		merged.Reason = msg.Status.Reason
	}
	if m.serviceTrust == nil {
		m.serviceTrust = map[string]api.ServiceTrustStatus{}
	}
	m.serviceTrust[msg.ServiceID] = merged
	m.trustServicesAvailable = true
	m.approvalModal = nil
	m.approvalNotice = "Approved publisher for " + msg.ServiceID + "."
	if strings.HasPrefix(m.warning, "Approval failed") {
		m.warning = ""
	}
	return *m, nil
}

func (m operatorModel) approvalModalLines(modal *operatorApprovalModal, width int) []string {
	now := m.trustNow()
	expiry := api.EvaluateCertificateExpiry(modal.ExpiresAt, now)
	publisher := strings.TrimSpace(operatorText(modal.PublisherName))
	publisherID := strings.TrimSpace(operatorText(modal.PublisherID))
	publisherLine := publisher
	if publisher != "" && publisherID != "" && publisher != publisherID {
		publisherLine = publisher + " (" + publisherID + ")"
	} else if publisherLine == "" {
		publisherLine = publisherID
	}
	if publisherLine == "" {
		publisherLine = "Not reported"
	}
	fingerprint := strings.TrimSpace(operatorText(modal.Fingerprint))
	short := (api.TrustCertificate{Fingerprint: fingerprint}).ShortFingerprint()
	if short == "" {
		short = "Not reported"
	}
	if fingerprint == "" {
		fingerprint = "Not reported"
	}
	expiryLine := "Not reported"
	if strings.TrimSpace(modal.ExpiresAt) != "" {
		expiryLine = operatorText(modal.ExpiresAt) + " · " + expiry.Label
	} else {
		expiryLine = expiry.Label
	}
	raw := []string{
		"Service: " + operatorText(modal.ServiceID),
		"Publisher: " + publisherLine,
		"Publisher ID: " + trustValueOrUnknown(modal.PublisherID),
		"Certificate fingerprint: " + fingerprint,
		"Fingerprint (short): " + short,
		"Certificate expiry: " + expiryLine,
		"",
		"Confirm (Enter / y) · Cancel (Esc / n)",
	}
	if modal.Submitting {
		raw = append(raw, "", "Submitting approval to Core…")
	}
	if modal.Error != "" {
		raw = append(raw, "", "Error: "+modal.Error)
	}
	lines := []string{}
	for _, line := range raw {
		if line == "" {
			lines = append(lines, "")
			continue
		}
		lines = append(lines, operatorReviewWrap(line, max(1, width))...)
	}
	return lines
}

func (m operatorModel) approvalModalView() string {
	modal := m.approvalModal
	if modal == nil {
		return m.View()
	}
	title := "Approve Service Publisher"
	w, h := max(1, m.width), max(1, m.height)
	width := max(20, min(100, m.width-4))
	if m.service != "" && m.navigationLevel() >= 2 {
		width = max(2, min(width, m.serviceContentPaneWidth()))
	}
	if m.service == "" {
		_, contentWidth, _ := m.l1Dimensions(w, h)
		width = max(2, min(width, contentWidth))
	}
	inner := max(1, width-2)
	content := m.approvalModalLines(modal, inner)
	if m.service == "" {
		_, contentWidth, innerHeight := m.l1Dimensions(w, h)
		available := max(2, innerHeight)
		height := min(available, max(3, len(content)+2))
		rows := operatorViewport(content, max(1, height-2), -1, nil)
		modalRows := ui.Modal(title, rows, width, height, operatorUITheme())
		left := max(0, (contentWidth-width)/2)
		body := []string{}
		for _, row := range modalRows {
			body = append(body, strings.Repeat(" ", left)+row)
		}
		padded := make([]string, max(0, (innerHeight-height)/2))
		padded = append(padded, body...)
		root := m.l1RootLabel()
		sub := m.l1SubviewLabel()
		link := m.l1LinkState()
		hints, help := m.l1FooterHints(link)
		return m.renderL1Frame(root, sub, title, link, padded, nil, m.focus == 1 && !m.railFocused, hints, help, nil)
	}
	context, global := m.overlayFooterParts()
	framed := m.width >= 40 && m.height >= 4
	available := max(2, m.height-2-len(context)-len(global))
	if framed {
		available = max(2, m.overlayContentHeight())
	}
	height := min(available, max(3, len(content)+2))
	rows := operatorViewport(content, max(1, height-2), -1, nil)
	modalRows := ui.Modal(title, rows, width, height, operatorUITheme())
	left := max(0, (m.width-width)/2)
	body := []string{}
	for _, row := range modalRows {
		body = append(body, strings.Repeat(" ", left)+row)
	}
	padded := make([]string, max(0, (available-height)/2))
	padded = append(padded, body...)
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
			Content:         boundedScreenRows(padded, m.overlayBodyWidth()),
			FooterHints:     m.overlayFooterHints(),
			FooterInset:     1,
		}
		return m.renderScreen(ui.Screen{LiteralBody: true, Body: frame.Content, Service: &frame})
	}
	return m.renderScreen(ui.Screen{Header: m.operatorConnectionHeader(m.width), Breadcrumb: m.navigationBreadcrumb(), Body: padded, ContextFooter: context, GlobalFooter: global})
}

func (m operatorModel) serviceTrustSummaryLines(width int) []string {
	status, ok := m.serviceTrustStatus(m.service)
	if !ok {
		return nil
	}
	label, tone := approvalStatusLabel(status.ApprovalStatus)
	if label == "" {
		return nil
	}
	expiry := api.EvaluateCertificateExpiry(status.CertExpiresAt, m.trustNow())
	lines := []string{
		operatorRender(operatorBaseStyle, "Approval: ") + operatorRender(operatorBaseStyle.Foreground(approvalToneColor(tone)), label),
		operatorRender(operatorBaseStyle, "Certificate: ") + operatorRender(operatorBaseStyle.Foreground(expiryStatusColor(expiry.Status)), expiry.Label),
	}
	publisher := strings.TrimSpace(operatorText(status.PublisherName))
	publisherID := strings.TrimSpace(operatorText(status.PublisherID))
	if publisher != "" && publisherID != "" && publisher != publisherID {
		lines = append(lines, serviceNormal("Publisher: "+publisher+" ("+publisherID+")"))
	} else if publisher != "" {
		lines = append(lines, serviceNormal("Publisher: "+publisher))
	} else if publisherID != "" {
		lines = append(lines, serviceNormal("Publisher: "+publisherID))
	}
	if fingerprint := strings.TrimSpace(operatorText(status.Fingerprint)); fingerprint != "" {
		lines = append(lines, serviceNormal("Fingerprint: "+fingerprint))
	}
	if reason := strings.TrimSpace(operatorText(status.Reason)); reason != "" {
		lines = append(lines, serviceNormal("Reason: "+reason))
	}
	return lines
}
