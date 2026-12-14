package app

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"io"
	"net/http"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorRegisterRows renders the public allowlist. Availability itself is
// shown as view status, never as proof that a registration completed.
func operatorRegisterRows(availability *api.OperatorRegisterAvailability, unsupported, stale bool) []string {
	if unsupported {
		return []string{"Core does not support registration."}
	}
	if availability == nil {
		return []string{"Registration availability is not loaded. Press F5/Ctrl+R to retry."}
	}
	rows := make([]string, 0, len(availability.Allowlist))
	for _, entry := range availability.Allowlist {
		rows = append(rows, operatorText(entry.Repo))
	}
	if len(rows) == 0 {
		rows = append(rows, "No approved release repositories are available.")
	}
	if stale {
		rows = append(rows, "Registration availability is stale. Press F5/Ctrl+R to refresh.")
	}
	return rows
}

func operatorRegisterReadFailure(err error) (notice string, clear bool, unsupported bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Registration sign-in required.", true, false
		case "permission_denied":
			return "Registration access denied.", true, false
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "Core does not support registration.", true, true
		case "binding_stale":
			return "Registration availability is stale. Press F5/Ctrl+R to refresh.", true, false
		case "source_unavailable":
			return "Core registration source unavailable. Press F5/Ctrl+R to retry.", false, false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Registration sign-in required.", true, false
		case http.StatusForbidden:
			return "Registration access denied.", true, false
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "Core does not support registration.", true, true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false, false
		}
	}
	return "Registration read failed. Press F5/Ctrl+R to retry.", false, false
}

type operatorRegisterForm struct {
	RepoIndex    int
	Repo         string
	Tag          string
	Commit       string
	SHA256       string
	Field        int
	Preview      *api.OperatorRegisterPreview
	Text         string
	Sent         bool
	Ticket       operatorTicket
	Binding      api.OperatorContext
	Expected     []byte
	Availability api.OperatorRegisterAvailability
}

type operatorRegisterPrepared struct {
	Ticket  operatorTicket               `json:"-"`
	Preview *api.OperatorRegisterPreview `json:"-"`
	Err     error                        `json:"-"`
}

type operatorRegisterSubmitted struct {
	Epoch      uint64
	Binding    api.OperatorContext `json:"-"`
	Expected   []byte              `json:"-"`
	Ticket     operatorTicket      `json:"-"`
	Preview    api.OperatorRegisterPreview
	Submission api.OperatorSubmission
	Err        error `json:"-"`
}

type operatorRegisterReloaded struct {
	Epoch        uint64
	Binding      api.OperatorContext `json:"-"`
	Availability api.OperatorRegisterAvailability
	Installed    api.OperatorPage[api.OperatorInstalledRow]
	Services     api.OperatorPage[api.OperatorService]
	Err          error `json:"-"`
}

func (m operatorModel) registerSelectedRepo() (string, int) {
	if m.register == nil || len(m.register.Allowlist) == 0 {
		return "", -1
	}
	if m.row >= 0 && m.row < len(m.register.Allowlist) {
		return m.register.Allowlist[m.row].Repo, m.row
	}
	return m.register.Allowlist[0].Repo, 0
}

// beginRegister opens a local, unsubmitted registration form. It performs no
// preview or execute; confirmation is a separate gesture.
func (m *operatorModel) beginRegister() tea.Cmd {
	if m.mutationBlocked() || m.loading || m.discovery == nil || !m.binding.Valid() ||
		m.operation != nil && !m.operation.Operation.CanClear() {
		return nil
	}
	if !m.pageSelectionCurrent() || m.registerStale || m.register == nil {
		return nil
	}
	if !m.register.Availability.Available {
		m.errorText = "Registration is unavailable: " + operatorReason(m.register.Availability)
		return nil
	}
	repo, index := m.registerSelectedRepo()
	if repo == "" {
		m.errorText = "No approved release repositories are available."
		return nil
	}
	m.registerForm = &operatorRegisterForm{
		RepoIndex: index, Repo: repo, Field: 0, Availability: *m.register,
	}
	return nil
}

func operatorRegisterFormValid(form *operatorRegisterForm) string {
	if form == nil {
		return "Registration form is unavailable."
	}
	if !api.OperatorRegisterAllowlistContains(form.Availability, form.Repo) {
		return "Repository must be one of the Core-approved release repositories."
	}
	if !api.OperatorRegisterTagValid(form.Tag) {
		return "Tag must be 1-128 characters using letters, digits, dot, underscore, slash or hyphen and start with a letter or digit."
	}
	if !api.OperatorRegisterCommitValid(form.Commit) {
		return "Expected commit must be a lowercase 40-character commit SHA."
	}
	if !api.OperatorRegisterSHA256Valid(form.SHA256) {
		return "Manifest SHA-256 must be a lowercase 64-character digest."
	}
	return ""
}

func (m *operatorModel) registerKey(key tea.KeyMsg) tea.Cmd {
	if key.String() == "ctrl+c" {
		m.invalidate()
		return tea.Quit
	}
	form := m.registerForm
	if form == nil || form.Sent {
		return nil
	}
	if key.Type == tea.KeyEsc {
		m.registerForm = nil
		return nil
	}
	if form.Preview == nil {
		if m.loading {
			return nil
		}
		switch key.Type {
		case tea.KeyTab:
			form.Field = (form.Field + 1) % 4
			return nil
		case tea.KeyShiftTab:
			form.Field = (form.Field + 3) % 4
			return nil
		case tea.KeyEnter:
			if form.Field < 3 {
				form.Field++
				return nil
			}
			return m.previewRegister()
		case tea.KeyUp, tea.KeyDown, tea.KeyLeft, tea.KeyRight:
			if form.Field == 0 {
				m.cycleRegisterRepo(key.Type == tea.KeyUp || key.Type == tea.KeyLeft)
			}
			return nil
		case tea.KeyBackspace, tea.KeyCtrlH:
			form.setFieldText(removeLastGrapheme(form.fieldText()))
			return nil
		case tea.KeySpace:
			if !key.Alt && form.Field > 0 {
				form.setFieldText(form.fieldText() + " ")
			}
			return nil
		case tea.KeyRunes:
			if !key.Alt && form.Field > 0 {
				form.setFieldText(form.fieldText() + string(key.Runes))
			}
			return nil
		}
		return nil
	}
	if key.String() == "ctrl+u" {
		form.Text = ""
		return nil
	}
	switch key.Type {
	case tea.KeyEnter:
		return m.submitRegister()
	case tea.KeyBackspace, tea.KeyCtrlH:
		form.Text = removeLastGrapheme(form.Text)
	case tea.KeySpace:
		if !key.Alt {
			form.Text += " "
		}
	case tea.KeyRunes:
		if !key.Alt {
			form.Text += printablePhraseRunes(key.Runes)
		}
	}
	return nil
}

func (form *operatorRegisterForm) fieldText() string {
	switch form.Field {
	case 1:
		return form.Tag
	case 2:
		return form.Commit
	case 3:
		return form.SHA256
	default:
		return ""
	}
}

func (form *operatorRegisterForm) setFieldText(value string) {
	switch form.Field {
	case 1:
		form.Tag = value
	case 2:
		form.Commit = value
	case 3:
		form.SHA256 = value
	}
}

func (m *operatorModel) cycleRegisterRepo(back bool) {
	form := m.registerForm
	if form == nil {
		return
	}
	rows := form.Availability.Allowlist
	if len(rows) < 2 {
		return
	}
	index := form.RepoIndex
	if back {
		index = (index + len(rows) - 1) % len(rows)
	} else {
		index = (index + 1) % len(rows)
	}
	form.RepoIndex = index
	form.Repo = rows[index].Repo
}

func (m *operatorModel) previewRegister() tea.Cmd {
	form := m.registerForm
	if m.mutationBlocked() || m.loading || form == nil || form.Preview != nil || form.Sent {
		return nil
	}
	if message := operatorRegisterFormValid(form); message != "" {
		m.errorText = message
		return nil
	}
	m.loading = true
	m.request++
	ticket, client, ctx, binding := m.ticket(), m.client, m.requestContext(), m.binding
	request := api.OperatorRegisterPreviewRequest{
		ExpectedRevision: form.Availability.ExpectedRevision, Repo: form.Repo, Tag: form.Tag,
		ExpectedCommit: form.Commit, ExpectedManifestSha256: form.SHA256,
	}
	return func() tea.Msg {
		result := operatorRegisterPrepared{Ticket: ticket}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		preview, err := client.OperatorRegisterPreview(ctx, request)
		if err == nil {
			err = operatorSameContext(ctx, client, binding)
		}
		result.Preview, result.Err = &preview, err
		if err != nil {
			result.Preview = nil
		}
		return result
	}
}

func (m *operatorModel) acceptRegisterPrepared(msg operatorRegisterPrepared) {
	if !m.current(msg.Ticket) || m.registerForm == nil || m.registerForm.Sent {
		return
	}
	m.loading = false
	if msg.Err != nil {
		m.errorText = api.SafeError(msg.Err)
		return
	}
	if msg.Preview == nil {
		m.errorText = api.SafeError(&api.OperatorError{Stage: "response"})
		return
	}
	m.registerForm.Preview = msg.Preview
	m.registerForm.Text = ""
	m.errorText = ""
}

func (m *operatorModel) submitRegister() tea.Cmd {
	return m.submitRegisterWithEntropy(rand.Reader)
}

func (m *operatorModel) submitRegisterWithEntropy(entropy io.Reader) tea.Cmd {
	form := m.registerForm
	if m.mutationBlocked() || form == nil || form.Preview == nil || form.Sent || m.loading {
		return nil
	}
	preview := *form.Preview
	if !api.OperatorRegisterConfirmationValid(preview, form.Text) {
		m.errorText = "Enter the exact displayed confirmation phrase."
		return nil
	}
	var nonce [24]byte
	if _, err := io.ReadFull(entropy, nonce[:]); err != nil {
		m.errorText = api.SafeError(api.OperatorInvalidRequestCause(err))
		return nil
	}
	key := hex.EncodeToString(nonce[:])
	request := api.OperatorExecuteRequest{PlanID: preview.PlanID, ExpectedRevision: preview.ExpectedRevision,
		IdempotencyKey: key, ConfirmationID: preview.Confirmation.ID, ConfirmationResponse: preview.Confirmation.PhraseKey}
	ticket := m.ticket()
	form.Sent = true
	form.Ticket = ticket
	form.Binding = m.binding
	form.Expected = append([]byte(nil), m.saved...)
	m.loading = true
	epoch, binding, expected, client, ctx := m.epoch, m.binding, form.Expected, m.client, m.ctx
	return func() tea.Msg {
		result := operatorRegisterSubmitted{Epoch: epoch, Binding: binding, Expected: expected, Ticket: ticket, Preview: preview}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		result.Submission, result.Err = client.OperatorRegisterExecute(ctx, request, preview)
		return result
	}
}

func (m *operatorModel) acceptRegisterSubmitted(msg operatorRegisterSubmitted) tea.Cmd {
	form := m.registerForm
	if msg.Epoch != m.epoch || form == nil || !form.Sent || form.Ticket != msg.Ticket {
		return nil
	}
	m.loading = false
	if msg.Err != nil {
		var failure *api.OperatorSubmissionFailure
		if errors.As(msg.Err, &failure) && failure.Dispatched {
			m.warning = "Registration outcome is UNKNOWN. No operation ID was admitted; do not replay or infer it from a list."
		} else {
			form.Sent = false
			m.errorText = api.SafeError(msg.Err)
		}
		return nil
	}
	operation := msg.Submission.Operation
	if operation.Scope != "" || operation.ActionID != "service_registration" ||
		operation.ServiceID != msg.Preview.Selection.TargetServiceID {
		m.warning = "Registration submission requires reconciliation under its original trusted context."
		return nil
	}
	m.operation = &api.OperatorReadback{Operation: operation, Result: msg.Submission.Result}
	m.registerOperationID = operation.OperationID
	m.registerForm = nil
	if raw, err := persistOperator(m.store, msg.Expected, operation, msg.Binding); err != nil {
		m.storageWarning(err)
	} else {
		m.saved = raw
		m.legacyRecord = false
	}
	return m.nextPollTick()
}

func (m *operatorModel) registerLines() []string {
	form := m.registerForm
	if form == nil {
		return nil
	}
	if form.Sent {
		return []string{"Register: submitting confirmed request; waiting for the Core operation."}
	}
	if form.Preview == nil {
		field := "repository"
		switch form.Field {
		case 1:
			field = "tag"
		case 2:
			field = "expected commit"
		case 3:
			field = "manifest SHA-256"
		}
		return []string{
			"Register released service",
			"  Repository: " + operatorText(form.Repo) + " (Tab/Arrows cycle the allowlist)",
			"  Tag: " + operatorText(form.Tag),
			"  Expected commit: " + operatorText(form.Commit),
			"  Manifest SHA-256: " + operatorText(form.SHA256),
			"Editing " + field + " · Tab next field · Enter " + map[bool]string{true: "previews registration", false: "next field"}[form.Field == 3] + " · Esc declines (no execute)",
		}
	}
	preview := form.Preview
	lines := []string{
		"Register preview: " + operatorText(preview.Selection.Repo) + " " + operatorText(preview.Selection.Tag),
		"  Target service: " + operatorText(preview.Selection.TargetServiceID),
		"  Expected commit: " + operatorText(preview.Selection.ExpectedCommit),
		"  Manifest SHA-256: " + operatorText(preview.Selection.ExpectedManifestSha256),
		"  Expires: " + operatorText(preview.ExpiresAt),
	}
	if preview.Confirmation.PhraseKey != nil {
		lines = append(lines, "Confirmation phrase: "+operatorText(*preview.Confirmation.PhraseKey))
	}
	lines = append(lines, "Type the exact phrase to confirm · Enter executes · Esc declines (no execute)")
	if form.Text != "" {
		lines = append(lines, "Confirmation: "+operatorText(form.Text))
	}
	return lines
}

// reloadRegister refreshes the allowlist availability, Installed and Services
// projections after a registration operation settles.
func (m *operatorModel) reloadRegister() tea.Cmd {
	if !m.binding.Valid() {
		return nil
	}
	epoch, binding, client, ctx := m.epoch, m.binding, m.client, m.ctx
	return func() tea.Msg {
		result := operatorRegisterReloaded{Epoch: epoch, Binding: binding}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		availability, err := client.OperatorRegisterAvailability(ctx)
		if err != nil {
			result.Err = err
			return result
		}
		installed, err := client.OperatorInstalled(ctx, nil)
		if err != nil {
			result.Err = err
			return result
		}
		services, err := client.OperatorServices(ctx, nil, "all")
		result.Availability, result.Installed, result.Services = availability, installed, services
		result.Err = err
		return result
	}
}

func (m *operatorModel) acceptRegisterReloaded(msg operatorRegisterReloaded) {
	if msg.Epoch != m.epoch || msg.Binding != m.binding {
		return
	}
	if msg.Err != nil {
		m.warning = api.SafeError(msg.Err)
		return
	}
	availability := msg.Availability
	m.register = &availability
	m.registerStale = false
	m.registerUnsupported = false
	if err := m.installed.append(msg.Installed, nil, func(r api.OperatorInstalledRow) string { return r.RowID }); err != nil {
		m.errorText = api.SafeError(err)
		return
	}
	if err := m.services.append(msg.Services, nil, func(r api.OperatorService) string { return r.ServiceID }); err != nil {
		m.errorText = api.SafeError(err)
		return
	}
	if m.pageSelections == nil {
		m.pageSelections = map[string]operatorPageSelection{}
	}
	selection := operatorPageSelection{m.epoch, m.service, "", "", m.binding}
	m.pageSelections["installed"] = selection
	m.pageSelections["overview"] = selection
}

func (m operatorModel) registerStatus() string {
	if m.registerUnsupported || m.register == nil {
		return ""
	}
	status := "Registration: " + operatorReason(m.register.Availability)
	if m.registerStale {
		status += " · availability stale; press r to refresh"
	}
	return status
}
