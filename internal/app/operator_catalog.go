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

// operatorCatalogRows renders the approved package list and its registration
// state. It never implies that a registered package is running.
func operatorCatalogRows(rows []api.OperatorCatalogRow) []string {
	var lines []string
	for _, row := range rows {
		state := "not installed"
		if row.Installed {
			state = "installed"
			if row.ServiceID != nil {
				state += " as " + *row.ServiceID
			}
			if row.InstalledVersion != nil {
				state += " (" + *row.InstalledVersion + ")"
			}
		}
		lines = append(lines, row.PackageID+": "+row.DisplayName+" ["+row.Category+"] · "+state)
	}
	return lines
}

func operatorCatalogReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Catalog sign-in required.", true
		case "permission_denied":
			return "Catalog access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Catalog projection.", true
		case "binding_stale":
			return "Catalog snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Catalog snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Catalog source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Catalog sign-in required.", true
		case http.StatusForbidden:
			return "Catalog access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Catalog projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Catalog read failed. Press F5/Ctrl+R to retry.", false
}

type operatorCatalogInstall struct {
	PackageID    string
	Availability *api.OperatorCatalogAvailability
	Preview      *api.OperatorCatalogPreview
	Text         string
	Review       bool
	Sent         bool
	Ticket       operatorTicket
	Binding      api.OperatorContext
	Expected     []byte
}

type operatorCatalogPrepared struct {
	Ticket       operatorTicket `json:"-"`
	PackageID    string
	Availability api.OperatorCatalogAvailability
	Preview      *api.OperatorCatalogPreview `json:"-"`
	Err          error                       `json:"-"`
}

type operatorCatalogSubmitted struct {
	Epoch      uint64
	Binding    api.OperatorContext `json:"-"`
	Expected   []byte              `json:"-"`
	Ticket     operatorTicket      `json:"-"`
	Preview    api.OperatorCatalogPreview
	Submission api.OperatorSubmission
	Err        error `json:"-"`
}

type operatorCatalogReloaded struct {
	Epoch     uint64
	Binding   api.OperatorContext `json:"-"`
	Catalog   api.OperatorPage[api.OperatorCatalogRow]
	Installed api.OperatorPage[api.OperatorInstalledRow]
	Err       error `json:"-"`
}

// beginCatalogInstall reads the availability and a bound preview for the
// selected package. It never executes; confirmation is a separate gesture.
func (m *operatorModel) beginCatalogInstall() tea.Cmd {
	if m.mutationBlocked() || m.loading || m.discovery == nil || !m.binding.Valid() ||
		m.operation != nil && !m.operation.Operation.CanClear() {
		return nil
	}
	if !m.pageSelectionCurrent() || m.catalog.Stale || m.row < 0 || m.row >= len(m.catalog.Rows) {
		return nil
	}
	row := m.catalog.Rows[m.row]
	m.request++
	m.loading = true
	ticket, client, ctx, binding := m.ticket(), m.client, m.requestContext(), m.binding
	m.catalogInstall = &operatorCatalogInstall{PackageID: row.PackageID}
	return func() tea.Msg {
		result := operatorCatalogPrepared{Ticket: ticket, PackageID: row.PackageID}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		availability, err := client.OperatorCatalogAvailability(ctx, row.PackageID)
		result.Availability = availability
		if err != nil {
			result.Err = err
			return result
		}
		if !availability.Availability.Available {
			return result
		}
		preview, err := client.OperatorCatalogPreview(ctx, row.PackageID, availability.ExpectedRevision)
		result.Preview = &preview
		result.Err = err
		if err != nil {
			return result
		}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
		}
		return result
	}
}

func (m *operatorModel) acceptCatalogPrepared(msg operatorCatalogPrepared) {
	if !m.current(msg.Ticket) || m.catalogInstall == nil || m.catalogInstall.PackageID != msg.PackageID {
		return
	}
	m.loading = false
	if msg.Err != nil {
		m.errorText = api.SafeError(msg.Err)
		m.catalogInstall = nil
		return
	}
	availability := msg.Availability
	m.catalogInstall.Availability = &availability
	if !availability.Availability.Available {
		m.catalogInstall.Preview = nil
		m.catalogInstall.Review = false
		return
	}
	if msg.Preview == nil {
		m.errorText = api.SafeError(&api.OperatorError{Stage: "response"})
		m.catalogInstall = nil
		return
	}
	m.catalogInstall.Preview = msg.Preview
	m.catalogInstall.Review = true
}

func (m *operatorModel) catalogInstallKey(key tea.KeyMsg) tea.Cmd {
	if key.String() == "ctrl+c" {
		m.invalidate()
		return tea.Quit
	}
	install := m.catalogInstall
	if install == nil || install.Sent {
		return nil
	}
	if key.Type == tea.KeyEsc {
		m.catalogInstall = nil
		return nil
	}
	if install.Preview == nil {
		return nil
	}
	switch key.Type {
	case tea.KeyEnter:
		return m.submitCatalogInstall()
	case tea.KeyBackspace, tea.KeyCtrlH:
		install.Text = removeLastGrapheme(install.Text)
	case tea.KeySpace:
		if !key.Alt {
			install.Text += " "
		}
	case tea.KeyRunes:
		if !key.Alt {
			install.Text += string(key.Runes)
		}
	}
	return nil
}

func (m *operatorModel) submitCatalogInstall() tea.Cmd {
	return m.submitCatalogInstallWithEntropy(rand.Reader)
}

func (m *operatorModel) submitCatalogInstallWithEntropy(entropy io.Reader) tea.Cmd {
	install := m.catalogInstall
	if m.mutationBlocked() || install == nil || install.Preview == nil || install.Sent || m.loading {
		return nil
	}
	preview := *install.Preview
	if !api.OperatorCatalogConfirmationValid(preview, install.Text) {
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
	install.Sent = true
	install.Ticket = ticket
	install.Binding = m.binding
	install.Expected = append([]byte(nil), m.saved...)
	m.loading = true
	epoch, binding, expected, client, ctx := m.epoch, m.binding, install.Expected, m.client, m.ctx
	return func() tea.Msg {
		result := operatorCatalogSubmitted{Epoch: epoch, Binding: binding, Expected: expected, Ticket: ticket, Preview: preview}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		result.Submission, result.Err = client.OperatorCatalogExecute(ctx, request, preview)
		return result
	}
}

func (m *operatorModel) acceptCatalogSubmitted(msg operatorCatalogSubmitted) tea.Cmd {
	install := m.catalogInstall
	if msg.Epoch != m.epoch || install == nil || !install.Sent || install.Ticket != msg.Ticket {
		return nil
	}
	m.loading = false
	if msg.Err != nil {
		var failure *api.OperatorSubmissionFailure
		if errors.As(msg.Err, &failure) && failure.Dispatched {
			m.warning = "Catalog install outcome is UNKNOWN. No operation ID was admitted; do not replay or infer it from a list."
		} else {
			install.Sent = false
			m.errorText = api.SafeError(msg.Err)
		}
		return nil
	}
	if msg.Submission.Operation.Scope != "" || msg.Submission.Operation.ActionID != "service_install" ||
		msg.Submission.Operation.ServiceID != msg.Preview.Selection.ServiceID {
		m.warning = "Catalog install submission requires reconciliation under its original trusted context."
		return nil
	}
	op := msg.Submission.Operation
	m.operation = &api.OperatorReadback{Operation: op, Result: msg.Submission.Result}
	m.catalogInstallOperationID = op.OperationID
	m.catalogInstall = nil
	if raw, err := persistOperator(m.store, msg.Expected, op, msg.Binding); err != nil {
		m.storageWarning(err)
	} else {
		m.saved = raw
		m.legacyRecord = false
	}
	return m.nextPollTick()
}

func (m *operatorModel) catalogInstallLines() []string {
	install := m.catalogInstall
	if install == nil {
		return nil
	}
	if install.Sent {
		return []string{"Catalog install: submitting confirmed request; waiting for the Core operation."}
	}
	if install.Preview == nil {
		if install.Availability == nil {
			return []string{"Catalog install: reading availability..."}
		}
		return []string{
			"Catalog install unavailable: " + operatorReason(install.Availability.Availability),
			"No install was started. Esc closes.",
		}
	}
	p := install.Preview
	lines := []string{
		"Install preview: " + p.Selection.PackageID,
		"  Release: " + p.Selection.Version + " · asset " + p.Selection.AssetName,
		"  Source: " + p.Selection.Source,
		"  Target service: " + p.Selection.ServiceID + " · service version " + p.Selection.ServiceVersion,
		"  Archive SHA-256: " + p.Selection.SHA256,
		"  Expires: " + p.ExpiresAt,
	}
	if p.Confirmation.PhraseKey != nil {
		lines = append(lines, "Confirmation phrase: "+*p.Confirmation.PhraseKey)
	}
	lines = append(lines, "Type the exact phrase to confirm · Enter executes · Esc declines (no execute)")
	if install.Text != "" {
		lines = append(lines, "Confirmation: "+operatorText(install.Text))
	}
	return lines
}

// reloadCatalogInstall refreshes the package and installed projections after a
// catalogue operation settles. Only the first page is read here; later reads
// continue through the ordinary paging path.
func (m *operatorModel) reloadCatalogInstall() tea.Cmd {
	if !m.binding.Valid() {
		return nil
	}
	epoch, binding, client, ctx := m.epoch, m.binding, m.client, m.ctx
	return func() tea.Msg {
		result := operatorCatalogReloaded{Epoch: epoch, Binding: binding}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		catalog, err := client.OperatorCatalog(ctx, nil)
		if err != nil {
			result.Err = err
			return result
		}
		installed, err := client.OperatorInstalled(ctx, nil)
		result.Catalog, result.Installed = catalog, installed
		result.Err = err
		return result
	}
}

func (m *operatorModel) acceptCatalogReloaded(msg operatorCatalogReloaded) {
	if msg.Epoch != m.epoch || msg.Binding != m.binding {
		return
	}
	if msg.Err != nil {
		m.warning = api.SafeError(msg.Err)
		return
	}
	if err := m.catalog.append(msg.Catalog, nil, func(r api.OperatorCatalogRow) string { return r.RowID }); err != nil {
		m.errorText = api.SafeError(err)
		return
	}
	if err := m.installed.append(msg.Installed, nil, func(r api.OperatorInstalledRow) string { return r.RowID }); err != nil {
		m.errorText = api.SafeError(err)
		return
	}
	if m.pageSelections == nil {
		m.pageSelections = map[string]operatorPageSelection{}
	}
	selection := operatorPageSelection{m.epoch, m.service, "", "", m.binding}
	m.pageSelections["catalog"] = selection
	m.pageSelections["installed"] = selection
}
