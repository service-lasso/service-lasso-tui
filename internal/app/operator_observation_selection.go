package app

import (
	"fmt"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Observation selection uses contract identifiers, never status, summary, name,
// value or another mutable display string. An absent ID permits nearest-row
// fallback; a still-present ID stays selected even when the source reorders.
func observationKeys[T any](rows []T, key func(T) string) []string {
	keys := make([]string, len(rows))
	for i, row := range rows {
		keys[i] = key(row)
	}
	return keys
}
func (m operatorModel) observationRowIdentities() []string {
	if records, ok := m.adminRecords(); ok {
		return observationKeys(records, func(r operatorAdminRecord) string { return r.ID })
	}
	switch m.journey {
	case "overview":
		return observationKeys(m.overviewServices(), func(r api.OperatorService) string { return r.ServiceID })
	case "graph":
		keys := []string{}
		counts := map[string]int{}
		for _, row := range m.graphTreeRows() {
			counts[row.ServiceID]++
			keys = append(keys, fmt.Sprintf("node:%s:%d", row.ServiceID, counts[row.ServiceID]))
		}
		return keys
	case "recovery":
		keys := observationKeys(m.recoveryHistory.Rows, func(r api.OperatorRecoveryRow) string {
			phase := ""
			if r.Phase != nil {
				phase = *r.Phase
			}
			return r.Kind + "\x00" + r.At + "\x00" + phase
		})
		return observationUniqueKeys(keys)
	case "logs":
		return observationKeys(m.logViewerRows(), func(r api.OperatorLogRow) string { return r.RowID })
	case "inbox":
		return observationKeys(m.inbox.Rows, func(r api.OperatorInboxRow) string { return r.RowID })
	case "queue":
		return observationKeys(m.queue.Rows, func(r api.OperatorQueueRow) string { return r.RowID })
	case "audit":
		return observationKeys(m.audit.Rows, func(r api.OperatorAuditRow) string { return r.RowID })
	case "history":
		return observationKeys(m.history.Rows, func(r api.OperatorHistoryRow) string { return r.RowID })
	case "health_history":
		return observationKeys(m.health.Rows, func(r api.OperatorHistoryRow) string { return r.RowID })
	case "instances":
		return observationKeys(m.instances.Rows, func(r api.OperatorInstanceRow) string { return r.ID })
	case "catalog":
		return observationKeys(m.catalog.Rows, func(r api.OperatorCatalogRow) string { return r.RowID })
	case "installed":
		return observationExpandedKeys(m.installed.Rows, func(r api.OperatorInstalledRow) string { return r.RowID }, operatorInstalledRows)
	case "network":
		return observationExpandedKeys(m.network.Rows, func(r api.OperatorNetworkRow) string { return r.RowID }, operatorNetworkRows)
	case "routes":
		return observationExpandedKeys(m.routes.Rows, func(r api.OperatorRoutesRow) string { return r.RowID }, operatorRoutesRows)
	case "secrets_broker":
		return observationExpandedKeys(m.secretsBroker.Rows, func(r api.OperatorSecretsBrokerRow) string { return r.RowID }, operatorSecretsBrokerRows)
	case "variables":
		return observationKeys(m.variables.Rows, func(r api.OperatorVariable) string { return r.Scope + "\x00" + r.Name })
	case "endpoints":
		return observationKeys(m.endpoints.Rows, func(r api.OperatorEndpoint) string { return r.Protocol + "\x00" + r.Label })
	case "setup":
		if m.setup != nil {
			return observationKeys(m.setup.Steps, func(r api.OperatorSetupStep) string { return r.StepID })
		}
	case "declared_actions":
		if m.actions != nil {
			return observationKeys(m.actions.Actions, func(r api.OperatorAction) string { return r.ActionID })
		}
	case "lifecycle":
		if m.lifecycle != nil {
			keys := observationKeys(m.lifecycle.Capabilities, func(r api.OperatorCapability) string { return r.ID })
			if pinnedClientService(m.service) {
				keys = append(keys, "pinned-release-check")
			}
			if m.actions != nil {
				for _, action := range m.actions.Actions {
					keys = append(keys, "declared:"+action.ActionID)
				}
			}
			return keys
		}
	case "fleet":
		keys := []string{}
		for _, r := range m.fleetBindings() {
			keys = append(keys, r.ActionID)
		}
		return keys
	case "config":
		if m.configTab == 1 {
			keys := []string{}
			for i := range m.configHistoryHeaderRows() {
				keys = append(keys, fmt.Sprintf("header:%d", i))
			}
			for _, r := range m.configHistory.Revisions {
				keys = append(keys, "backup:"+r.RevisionID)
			}
			return keys
		}
		if m.config != nil {
			keys := []string{}
			for _, r := range m.config.Fields {
				keys = append(keys, "field:"+r.Selector)
			}
			for _, r := range m.config.Catalogs {
				keys = append(keys, "catalog:"+r.Selector)
			}
			return keys
		}
	case "service_access":
		keys := []string{"access:scope"}
		for _, row := range m.serviceSecurity.Rows {
			if row.Actor != nil {
				keys = append(keys, "access:actor", "access:permissions")
				for _, permission := range row.Actor.Permissions {
					keys = append(keys, "access:permission:"+permission)
				}
			}
		}
		if !m.serviceSecurity.Complete {
			keys = append(keys, "access:incomplete")
		}
		return keys
	case "service_secrets":
		keys := []string{"secrets:scope"}
		for _, row := range m.serviceBroker.Rows {
			for _, service := range row.ServiceIDs {
				if service == m.service {
					keys = append(keys, "secrets:ref:"+row.RowID)
					break
				}
			}
		}
		if len(keys) == 1 {
			keys = append(keys, "secrets:empty")
		}
		return keys
	case "security":
		keys := []string{}
		for _, r := range m.security.Rows {
			for i := range operatorSecurityRows([]api.OperatorSecurityRow{r}) {
				keys = append(keys, fmt.Sprintf("%s:%d", r.RowID, i))
			}
		}
		return keys
	case "mcp":
		keys := []string{}
		for _, r := range m.mcp.Rows {
			for i := range operatorMcpRows([]api.OperatorMcpRow{r}) {
				keys = append(keys, fmt.Sprintf("%s:%d", r.RowID, i))
			}
		}
		return keys
	case "telemetry":
		keys := []string{}
		for _, r := range m.telemetry.Rows {
			for i := range operatorTelemetryRows([]api.OperatorTelemetryRow{r}) {
				keys = append(keys, fmt.Sprintf("%s:%d", r.RowID, i))
			}
		}
		return keys
	}
	return nil
}
func (m operatorModel) observationSelectedIdentity() string {
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() {
		return ""
	}
	keys := m.observationRowIdentities()
	if m.focus == 1 && m.row >= 0 && m.row < len(keys) {
		return keys[m.row]
	}
	return ""
}
func (m *operatorModel) restoreObservationSelection(identity string, offset int) {
	if identity != "" {
		for i, key := range m.observationRowIdentities() {
			if key == identity {
				m.row = i
				m.scroll = max(0, i-offset)
				break
			}
		}
	}
	m.clampJourneyPosition()
}

func observationExpandedKeys[T any](rows []T, key func(T) string, render func([]T) []string) []string {
	keys := []string{}
	for _, row := range rows {
		for i := range render([]T{row}) {
			keys = append(keys, fmt.Sprintf("%s:%d", key(row), i))
		}
	}
	return keys
}

// A single presentation fence survives invalidation of a form's visible data.
// It is scoped to the same read and never supplies a draft or mutation grant.
type observationSelection struct {
	Scope    observationScope
	Ticket   operatorTicket
	Identity string
	Offset   int
}

func (m *operatorModel) captureObservationSelection() {
	scope := m.observationScope()
	identity, offset := m.observationSelectedIdentity(), m.row-m.scroll
	if identity == "" && !m.observationDisplayBlocked() && m.observationForegroundSelection.Scope == scope && m.observationForegroundSelection.Ticket == m.ticket() {
		identity = m.observationForegroundSelection.Identity
		offset = m.observationForegroundSelection.Offset
	}
	m.observationForegroundSelection = observationSelection{scope, m.ticket(), identity, offset}
}
func (m *operatorModel) bindObservationSelection(scope observationScope) {
	if m.observationForegroundSelection.Scope != scope {
		m.observationForegroundSelection = observationSelection{}
	} else {
		m.observationForegroundSelection.Ticket = m.ticket()
	}
}
func (m operatorModel) foregroundObservationSelection(ticket operatorTicket) (string, int) {
	if identity := m.observationSelectedIdentity(); identity != "" {
		return identity, m.row - m.scroll
	}
	retained := m.observationForegroundSelection
	if retained.Ticket == ticket && retained.Scope == m.observationScope() && !m.observationDisplayBlocked() {
		return retained.Identity, retained.Offset
	}
	return "", m.row - m.scroll
}

// Ambiguous source tuples cannot safely identify a row after reorder.
func observationUniqueKeys(keys []string) []string {
	count := map[string]int{}
	for _, key := range keys {
		count[key]++
	}
	for i, key := range keys {
		if count[key] != 1 {
			keys[i] = ""
		}
	}
	return keys
}
