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
	switch m.journey {
	case "overview":
		return observationKeys(m.overviewServices(), func(r api.OperatorService) string { return r.ServiceID })
	case "logs":
		return observationKeys(m.logs.Rows, func(r api.OperatorLogRow) string { return r.RowID })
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
