package app

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"net/http"
	"unicode"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorConfigHistoryState is the Config view's local, replaceable history
// observation. It never carries backup content, only the bounded projection.
type operatorConfigHistoryState struct {
	Pages       int
	Loaded      bool
	Unsupported bool
	Stale       bool
	CurrentHash string
	Revisions   []api.OperatorConfigRevision
	Next        *string
	Complete    bool
	Drift       *api.OperatorConfigDrift
	Diff        *api.OperatorConfigDiff
	Restore     *operatorConfigRestore
	OperationID string
}

type operatorConfigRestore struct {
	RevisionID       string
	ExpectedRevision string
	Plan             *api.OperatorConfigRestorePreview
	Text             string
	Sent             bool
	Ticket           operatorTicket
	Binding          api.OperatorContext
	Expected         []byte
}

type operatorConfigHistoryLoaded struct {
	Ticket  operatorTicket `json:"-"`
	Cursor  *string        `json:"-"`
	Backups api.OperatorConfigBackups
	Drift   *api.OperatorConfigDrift `json:"-"`
	Err     error                    `json:"-"`
}

type operatorConfigDiffLoaded struct {
	Ticket     operatorTicket `json:"-"`
	RevisionID string
	Diff       api.OperatorConfigDiff
	Err        error `json:"-"`
}

type operatorConfigRestorePrepared struct {
	Ticket     operatorTicket `json:"-"`
	RevisionID string
	Form       *api.OperatorConfigForm `json:"-"`
	Plan       api.OperatorConfigRestorePreview
	Err        error `json:"-"`
}

type operatorConfigRestoreSubmitted struct {
	Epoch      uint64
	Binding    api.OperatorContext `json:"-"`
	Expected   []byte              `json:"-"`
	Ticket     operatorTicket      `json:"-"`
	Service    string
	Plan       api.OperatorConfigRestorePreview
	Submission api.OperatorSubmission
	Err        error `json:"-"`
}

type operatorConfigReloaded struct {
	Ticket  operatorTicket `json:"-"`
	Form    api.OperatorConfigForm
	Backups api.OperatorConfigBackups
	Drift   api.OperatorConfigDrift
	Err     error `json:"-"`
}

func configHistoryReadFailure(err error) (notice string, unsupported bool) {
	var public *api.OperatorPublicError
	if errors.As(err, &public) {
		switch public.Code {
		case "not_found", "unsupported_capability", "unsupported_version", "unsupported_selector":
			return "Core does not support config history.", true
		case "authentication_required":
			return "Config history sign-in required.", false
		case "permission_denied":
			return "Configuration history access denied.", false
		case "binding_stale", "snapshot_expired", "source_replaced":
			return "Config history snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core configuration source unavailable. Toggle Config history to retry.", false
		}
	}
	var transport *api.OperatorError
	if errors.As(err, &transport) {
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Config history sign-in required.", false
		case http.StatusForbidden:
			return "Configuration history access denied.", false
		case http.StatusNotFound, http.StatusMethodNotAllowed, http.StatusNotImplemented:
			return "Core does not support config history.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Toggle Config history to retry.", false
		}
	}
	return api.SafeError(err), false
}

func (m *operatorModel) loadConfigHistory(cursor *string) tea.Cmd {
	scope := m.observationScope()
	if p := m.observations[scope]; p.InFlight {
		var saved *string
		if cursor != nil {
			value := *cursor
			saved = &value
		}
		p.Pending = &observationPending{m.ticket(), saved}
		m.setObservation(scope, p)
		return nil
	}
	if m.discovery == nil || !api.OperatorServiceID(m.service) || !m.binding.Valid() {
		return nil
	}
	m.request++
	m.bindObservationSelection(scope)
	m.loading = true
	if m.cancel != nil {
		m.cancel()
	}
	ctx, cancel := context.WithCancel(m.ctx)
	m.cancel = cancel
	ticket, client, binding, service := m.ticket(), m.client, m.binding, m.service
	gate := m.observationGate(scope)
	var saved *string
	if cursor != nil {
		value := *cursor
		saved = &value
	}
	return func() tea.Msg {
		defer cancel()
		result := operatorConfigHistoryLoaded{Ticket: ticket, Cursor: saved}
		select {
		case gate <- struct{}{}:
			defer func() { <-gate }()
		case <-ctx.Done():
			result.Err = ctx.Err()
			return result
		}
		if ctx.Err() != nil {
			result.Err = ctx.Err()
			return result
		}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		backups, err := client.OperatorConfigBackups(ctx, service, saved)
		result.Backups = backups
		result.Err = err
		if err != nil {
			return result
		}
		if saved == nil {
			drift, driftErr := client.OperatorConfigDrift(ctx, service)
			if driftErr != nil {
				result.Err = driftErr
				return result
			}
			result.Drift = &drift
		}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
		}
		return result
	}
}

func (m *operatorModel) acceptConfigHistoryLoaded(msg operatorConfigHistoryLoaded) {
	if !m.current(msg.Ticket) {
		return
	}
	m.loading = false
	if msg.Err != nil {
		notice, unsupported := configHistoryReadFailure(msg.Err)
		m.errorText = notice
		m.configHistory.Unsupported = unsupported
		m.configHistory.Stale = true
		return
	}
	if msg.Cursor == nil {
		m.configHistory.Pages = 0
		m.configHistory.Revisions = nil
		m.configHistory.Next = nil
	} else if m.configHistory.Next == nil || *m.configHistory.Next != *msg.Cursor {
		m.errorText = "The config history page is no longer current. Press F5/Ctrl+R to refresh."
		m.configHistory.Stale = true
		return
	}
	seen := make(map[string]bool, len(m.configHistory.Revisions))
	for _, revision := range m.configHistory.Revisions {
		seen[revision.RevisionID] = true
	}
	for _, revision := range msg.Backups.Revisions {
		if seen[revision.RevisionID] {
			m.errorText = "Core returned a duplicate configuration backup row."
			m.configHistory.Stale = true
			return
		}
		seen[revision.RevisionID] = true
	}
	m.configHistory.Revisions = append(m.configHistory.Revisions, msg.Backups.Revisions...)
	if len(m.configHistory.Revisions) > 4096 {
		m.configHistory.Revisions = m.configHistory.Revisions[:4096]
		m.errorText = "Core configuration history exceeded the client row bound."
		m.configHistory.Stale = true
		return
	}
	m.configHistory.Pages++
	m.configHistory.CurrentHash = msg.Backups.CurrentHash
	m.configHistory.Next = msg.Backups.Page.NextCursor
	m.configHistory.Complete = msg.Backups.Page.NextCursor == nil
	m.configHistory.Loaded = true
	m.configHistory.Unsupported = false
	m.configHistory.Stale = false
	if msg.Drift != nil {
		m.configHistory.Drift = msg.Drift
	}
	m.errorText = ""
	m.acceptPageSelection(msg.Ticket)
	m.clampJourneyPosition()
}

func (m *operatorModel) loadConfigDiff(revisionID string) tea.Cmd {
	if !api.OperatorServiceID(m.service) || !api.OperatorConfigRevisionID(revisionID) || !m.binding.Valid() {
		return nil
	}
	m.request++
	m.loading = true
	ticket, client, ctx, binding, service := m.ticket(), m.client, m.requestContext(), m.binding, m.service
	return func() tea.Msg {
		result := operatorConfigDiffLoaded{Ticket: ticket, RevisionID: revisionID}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		diff, err := client.OperatorConfigDiff(ctx, service, revisionID)
		result.Diff, result.Err = diff, err
		if err == nil {
			if err := operatorSameContext(ctx, client, binding); err != nil {
				result.Err = err
			}
		}
		return result
	}
}

func (m *operatorModel) acceptConfigDiffLoaded(msg operatorConfigDiffLoaded) {
	if !m.current(msg.Ticket) {
		return
	}
	m.loading = false
	if msg.Err != nil {
		notice, _ := configHistoryReadFailure(msg.Err)
		m.errorText = notice
		m.configHistory.Stale = true
		return
	}
	diff := msg.Diff
	m.configHistory.Diff = &diff
	m.configHistory.Restore = nil
	m.errorText = ""
	m.row, m.scroll = 0, 0
}

// A retained continuation belongs only to its admitted, non-stale history read.
// The scoped key declaration and its reducer handler share this predicate.
func (m operatorModel) configHistoryContinuationAvailable() bool {
	return m.journey == "config" && m.configTab == 1 && !m.loading && m.configHistory.Diff == nil && m.configHistory.Next != nil && m.configHistory.Loaded && !m.configHistory.Stale && m.pageSelectionCurrent()
}

// Preserve the existing restore readiness contract for both presentation and
// the guarded preview; this grants no execution or confirmation authority.
func (m operatorModel) configRestoreAvailable(revisionID string) bool {
	return !m.mutationBlocked() && !m.loading && m.discovery != nil && m.binding.Valid() && api.OperatorConfigRevisionID(revisionID) && m.pageSelectionCurrent()
}

func (m *operatorModel) beginConfigRestore(revisionID string) tea.Cmd {
	if !m.configRestoreAvailable(revisionID) {
		return nil
	}
	m.request++
	m.loading = true
	ticket, client, ctx, binding, service := m.ticket(), m.client, m.requestContext(), m.binding, m.service
	return func() tea.Msg {
		result := operatorConfigRestorePrepared{Ticket: ticket, RevisionID: revisionID}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		form, err := client.OperatorConfigForm(ctx, service)
		if err != nil {
			result.Err = err
			return result
		}
		result.Form = &form
		plan, err := client.OperatorConfigRestorePreview(ctx, service, revisionID, form.DefinitionRevision)
		result.Plan, result.Err = plan, err
		if err == nil {
			if err := operatorSameContext(ctx, client, binding); err != nil {
				result.Err = err
			}
		}
		return result
	}
}

func (m *operatorModel) acceptConfigRestorePrepared(msg operatorConfigRestorePrepared) {
	if !m.current(msg.Ticket) {
		return
	}
	m.loading = false
	if msg.Form != nil && msg.Form.ServiceID == m.service {
		m.config = msg.Form
	}
	if msg.Err != nil {
		notice, unsupported := configHistoryReadFailure(msg.Err)
		m.configHistory.Restore = nil
		m.configHistory.Stale = true
		m.configHistory.Unsupported = m.configHistory.Unsupported || unsupported
		m.errorText = notice
		return
	}
	plan := msg.Plan
	m.configHistory.Restore = &operatorConfigRestore{
		RevisionID: msg.RevisionID, ExpectedRevision: plan.ExpectedRevision, Plan: &plan,
	}
	m.configHistory.Diff = nil
	m.errorText = ""
	m.row, m.scroll = 0, 0
}

func (m *operatorModel) submitConfigRestore() tea.Cmd {
	return m.submitConfigRestoreWithEntropy(rand.Reader)
}

func (m *operatorModel) submitConfigRestoreWithEntropy(entropy io.Reader) tea.Cmd {
	restore := m.configHistory.Restore
	if m.mutationBlocked() || restore == nil || restore.Plan == nil || restore.Sent || m.loading {
		return nil
	}
	plan := *restore.Plan
	if !api.OperatorConfigRestoreConfirmationValid(plan, restore.Text) || plan.Confirmation.ID == nil {
		m.errorText = "Enter the exact displayed confirmation phrase."
		return nil
	}
	var nonce [24]byte
	if _, err := io.ReadFull(entropy, nonce[:]); err != nil {
		m.errorText = api.SafeError(api.OperatorInvalidRequestCause(err))
		return nil
	}
	key := hex.EncodeToString(nonce[:])
	request := api.OperatorConfigRestoreExecuteRequest{
		PlanID: plan.PlanID, ExpectedRevision: plan.ExpectedRevision, IdempotencyKey: key,
		ConfirmationID: *plan.Confirmation.ID, ConfirmationResponse: restore.Text,
	}
	ticket := m.ticket()
	restore.Sent = true
	restore.Ticket = ticket
	restore.Binding = m.binding
	restore.Expected = append([]byte(nil), m.saved...)
	m.loading = true
	epoch, binding, expected, service, client, ctx := m.epoch, m.binding, restore.Expected, m.service, m.client, m.ctx
	return func() tea.Msg {
		result := operatorConfigRestoreSubmitted{Epoch: epoch, Binding: binding, Expected: expected,
			Ticket: ticket, Service: service, Plan: plan}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		result.Submission, result.Err = client.OperatorConfigRestoreExecute(ctx, service, plan.RevisionID, plan, request)
		return result
	}
}

func (m *operatorModel) acceptConfigRestoreSubmitted(msg operatorConfigRestoreSubmitted) tea.Cmd {
	restore := m.configHistory.Restore
	if msg.Epoch != m.epoch || restore == nil || !restore.Sent || restore.Ticket != msg.Ticket {
		return nil
	}
	m.loading = false
	if msg.Err != nil {
		var failure *api.OperatorSubmissionFailure
		if errors.As(msg.Err, &failure) && failure.Dispatched {
			m.warning = "Config restore outcome is UNKNOWN. No operation ID was admitted; do not replay or infer it from a list."
		} else {
			notice, unsupported := configHistoryReadFailure(msg.Err)
			restore.Sent = false
			m.configHistory.Unsupported = m.configHistory.Unsupported || unsupported
			m.errorText = notice
		}
		return nil
	}
	if msg.Submission.Operation.Scope != "" || msg.Submission.Operation.ActionID != "service_configure" ||
		msg.Submission.Operation.ServiceID != msg.Service {
		m.warning = "Config restore submission requires reconciliation under its original trusted context."
		return nil
	}
	op := msg.Submission.Operation
	m.operation = &api.OperatorReadback{Operation: op, Result: msg.Submission.Result}
	m.configHistory.OperationID = op.OperationID
	m.configHistory.Restore = nil
	if raw, err := persistOperator(m.store, msg.Expected, op, msg.Binding); err != nil {
		m.storageWarning(err)
	} else {
		m.saved = raw
		m.legacyRecord = false
	}
	return m.nextPollTick()
}

func (m *operatorModel) reloadConfigHistory() tea.Cmd {
	if m.discovery == nil || !api.OperatorServiceID(m.service) || !m.binding.Valid() {
		return nil
	}
	m.request++
	m.loading = true
	ticket, client, ctx, binding, service := m.ticket(), m.client, m.requestContext(), m.binding, m.service
	return func() tea.Msg {
		result := operatorConfigReloaded{Ticket: ticket}
		if err := operatorSameContext(ctx, client, binding); err != nil {
			result.Err = err
			return result
		}
		form, err := client.OperatorConfigForm(ctx, service)
		if err != nil {
			result.Err = err
			return result
		}
		backups, err := client.OperatorConfigBackups(ctx, service, nil)
		if err != nil {
			result.Err = err
			return result
		}
		drift, err := client.OperatorConfigDrift(ctx, service)
		result.Form, result.Backups, result.Drift, result.Err = form, backups, drift, err
		if err == nil {
			if err := operatorSameContext(ctx, client, binding); err != nil {
				result.Err = err
			}
		}
		return result
	}
}

func (m *operatorModel) acceptConfigReloaded(msg operatorConfigReloaded) {
	if !m.current(msg.Ticket) {
		return
	}
	m.loading = false
	if msg.Err != nil {
		m.errorText = api.SafeError(msg.Err)
		return
	}
	m.config = &msg.Form
	m.configHistory.Revisions = append([]api.OperatorConfigRevision(nil), msg.Backups.Revisions...)
	m.configHistory.CurrentHash = msg.Backups.CurrentHash
	m.configHistory.Next = msg.Backups.Page.NextCursor
	m.configHistory.Complete = msg.Backups.Page.NextCursor == nil
	m.configHistory.Drift = &msg.Drift
	m.configHistory.Loaded = true
	m.configHistory.Unsupported = false
	m.configHistory.Stale = false
	m.errorText = ""
	m.acceptPageSelection(msg.Ticket)
	m.clampJourneyPosition()
}

func (m *operatorModel) configHistoryBackupOffset() int {
	return len(m.configHistoryHeaderRows())
}

func (m *operatorModel) configHistoryBackup() *api.OperatorConfigRevision {
	if m.configTab != 1 || m.configHistory.Restore != nil || m.configHistory.Diff != nil {
		return nil
	}
	index := m.row - m.configHistoryBackupOffset()
	if index < 0 || index >= len(m.configHistory.Revisions) {
		return nil
	}
	return &m.configHistory.Revisions[index]
}

func operatorConfigDiffRows(diff api.OperatorConfigDiff) []string {
	rows := []string{}
	for _, line := range diff.Lines {
		marker := " "
		switch line.Kind {
		case "added":
			marker = "+"
		case "removed":
			marker = "-"
		}
		rows = append(rows, marker+" "+operatorText(line.Text))
	}
	if diff.Truncated {
		rows = append(rows, "[truncated]")
	}
	if len(diff.Lines) == 0 {
		rows = append(rows, "No differences.")
	}
	return rows
}

func (m operatorModel) configHistoryHeaderRows() []string {
	rows := []string{}
	if !m.configHistory.Loaded {
		if m.configHistory.Unsupported {
			rows = append(rows, "Core does not support config history.")
		} else {
			rows = append(rows, "Config history not loaded. Toggle Config history to retry.")
		}
		return rows
	}
	if m.configHistory.Stale {
		rows = append(rows, "Config history snapshot is stale. Press F5/Ctrl+R to refresh.")
	}
	if drift := m.configHistory.Drift; drift != nil {
		summary := drift.Summary
		rows = append(rows, fmt.Sprintf("Drift: total=%d unchanged=%d changed=%d missing=%d unmanaged=%d drifted=%d",
			summary.Total, summary.Unchanged, summary.Changed, summary.Missing, summary.Unmanaged, summary.Drifted))
		rows = append(rows, fmt.Sprintf("Drift checked: %s · configured=%t", drift.CheckedAt, drift.Configured))
	} else {
		rows = append(rows, "Drift: not loaded")
	}
	rows = append(rows, "Current hash: "+m.configHistory.CurrentHash)
	return rows
}

func (m operatorModel) configHistoryRows() []string {
	if restore := m.configHistory.Restore; restore != nil {
		return m.configRestoreLines()
	}
	if diff := m.configHistory.Diff; diff != nil {
		rows := []string{fmt.Sprintf("Diff backup %s vs current · backupHash=%s currentHash=%s",
			diff.RevisionID, diff.BackupHash, diff.CurrentHash)}
		rows = append(rows, operatorConfigDiffRows(*diff)...)
		return rows
	}
	rows := m.configHistoryHeaderRows()
	for _, revision := range m.configHistory.Revisions {
		reason := "(none)"
		if revision.Reason != nil {
			reason = *revision.Reason
		}
		rows = append(rows, fmt.Sprintf("%s  %s  %s  %s  prev=%s cur=%s %s",
			revision.RevisionID, revision.CreatedAt, operatorText(revision.Actor), operatorText(reason),
			revision.PreviousHash[:12], revision.CurrentHash[:12], revision.ValidationStatus))
	}
	if m.configHistory.Loaded && len(m.configHistory.Revisions) == 0 {
		rows = append(rows, "No configuration backups.")
	}
	if m.configHistory.Next != nil {
		rows = append(rows, "More backups: n")
	}
	return rows
}

func (m operatorModel) configRestoreLines() []string {
	restore := m.configHistory.Restore
	if restore == nil {
		return nil
	}
	if restore.Sent {
		return []string{"Config restore: submitting confirmed request; waiting for the Core operation."}
	}
	if restore.Plan == nil {
		return []string{"Restore preview unavailable. Esc declines."}
	}
	plan := restore.Plan
	lines := []string{
		"Restore preview: backup " + plan.RevisionID,
		"  Expected definition revision: " + plan.ExpectedRevision,
		"  Backup hash: " + plan.BackupHash,
		"  Current hash: " + plan.CurrentHash,
		fmt.Sprintf("  Changes: +%d added, -%d removed", plan.DiffSummary.Added, plan.DiffSummary.Removed),
		"  Expires: " + plan.ExpiresAt,
	}
	if plan.Confirmation.PhraseKey != nil {
		lines = append(lines, "Confirmation phrase: "+operatorText(*plan.Confirmation.PhraseKey))
	}
	lines = append(lines, "Type the exact phrase to confirm · Enter executes · Esc declines (no execute)")
	if restore.Text != "" {
		lines = append(lines, "Confirmation: "+operatorText(restore.Text))
	}
	return lines
}

func (m *operatorModel) configHistoryKey(key tea.KeyMsg) (tea.Cmd, bool) {
	if m.journey != "config" {
		return nil, false
	}
	if m.configHistory.Restore != nil {
		return m.configRestoreKey(key), true
	}
	if m.configTab == 1 {
		switch key.String() {
		case "h":
			m.configTab = 0
			m.configHistory.Diff = nil
			m.row, m.scroll = 0, 0
			if m.config == nil {
				return m.load(nil), true
			}
			return nil, true
		case "esc":
			if m.configHistory.Diff != nil {
				m.configHistory.Diff = nil
				m.row, m.scroll = 0, 0
				return nil, true
			}
			return nil, false
		case "r":
			if m.loading {
				return nil, true
			}
			if diff := m.configHistory.Diff; diff != nil {
				return m.beginConfigRestore(diff.RevisionID), true
			}
			if backup := m.configHistoryBackup(); backup != nil {
				return m.beginConfigRestore(backup.RevisionID), true
			}
			return m.loadConfigHistory(nil), true
		case "enter":
			if m.loading || m.configHistory.Diff != nil {
				return nil, true
			}
			if backup := m.configHistoryBackup(); backup != nil {
				return m.loadConfigDiff(backup.RevisionID), true
			}
			return nil, true
		case "n":
			if !m.bindingAllowed("n") {
				return nil, true
			}
			return m.loadConfigHistory(m.configHistory.Next), true
		}
		return nil, false
	}
	if key.String() == "h" && !m.loading {
		m.configTab = 1
		if !m.configHistory.Loaded || m.configHistory.Stale {
			return m.loadConfigHistory(nil), true
		}
		return nil, true
	}
	return nil, false
}

func (m *operatorModel) configRestoreKey(key tea.KeyMsg) tea.Cmd {
	restore := m.configHistory.Restore
	if restore == nil || restore.Sent {
		return nil
	}
	switch key.String() {
	case "esc":
		m.configHistory.Restore = nil
		m.errorText = ""
		m.row, m.scroll = 0, 0
		return nil
	case "ctrl+c":
		m.invalidate()
		return tea.Quit
	case "enter":
		return m.submitConfigRestore()
	case "ctrl+u":
		restore.Text = ""
		return nil
	}
	switch key.Type {
	case tea.KeyBackspace, tea.KeyCtrlH:
		restore.Text = removeLastGrapheme(restore.Text)
	case tea.KeySpace:
		if !key.Alt {
			restore.Text += " "
		}
	case tea.KeyRunes:
		if !key.Alt {
			restore.Text += printablePhraseRunes(key.Runes)
		}
	}
	return nil
}

// printablePhraseRunes drops control runes so a terminal that reports Ctrl-U
// or NUL as a rune cannot smuggle an invisible byte into a typed phrase.
func printablePhraseRunes(runes []rune) string {
	out := make([]rune, 0, len(runes))
	for _, r := range runes {
		if !unicode.IsControl(r) {
			out = append(out, r)
		}
	}
	return string(out)
}
