package app

import "time"

// Admin projections enforce authorization on their own HTTP routes and have
// no entries in Core's closed discovery capability catalog.
func operatorAdminJourney(journey string) bool {
	switch journey {
	case "service_access", "service_secrets", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "catalog", "register", "instances":
		return true
	default:
		return false
	}
}

func (m *operatorModel) adminReadFailed(err error) bool {
	switch m.journey {
	case "service_access":
		adminPageReadFailed(m, &m.serviceSecurity, operatorSecurityReadFailure, err)
	case "security":
		adminPageReadFailed(m, &m.security, operatorSecurityReadFailure, err)
	case "mcp":
		adminPageReadFailed(m, &m.mcp, operatorMcpReadFailure, err)
	case "network":
		adminPageReadFailed(m, &m.network, operatorNetworkReadFailure, err)
	case "installed":
		adminPageReadFailed(m, &m.installed, operatorInstalledReadFailure, err)
	case "routes":
		adminPageReadFailed(m, &m.routes, operatorRoutesReadFailure, err)
	case "telemetry":
		adminPageReadFailed(m, &m.telemetry, operatorTelemetryReadFailure, err)
	case "service_secrets":
		adminPageReadFailed(m, &m.serviceBroker, operatorSecretsBrokerReadFailure, err)
	case "secrets_broker":
		adminPageReadFailed(m, &m.secretsBroker, operatorSecretsBrokerReadFailure, err)
	case "catalog":
		adminPageReadFailed(m, &m.catalog, operatorCatalogReadFailure, err)
	case "register":
		notice, clear, unsupported := operatorRegisterReadFailure(err)
		m.errorText = notice
		m.registerUnsupported = unsupported
		if clear {
			m.register = nil
			m.registerStale = false
			delete(m.pageSelections, m.journey)
		} else {
			m.registerStale = true
		}
	case "instances":
		adminPageReadFailed(m, &m.instances, operatorInstancesReadFailure, err)
	default:
		return false
	}
	return true
}

func adminPageReadFailed[T any](m *operatorModel, page *operatorPageState[T], classify func(error) (string, bool), err error) {
	notice, clear := classify(err)
	m.errorText = notice
	if clear {
		*page = operatorPageState[T]{}
		delete(m.pageSelections, m.journey)
		return
	}
	page.Stale = true
}

func (m operatorModel) adminSnapshotStatus() string {
	now := m.observationTime()
	switch m.journey {
	case "service_access":
		return m.serviceSecurity.statusAt(now)
	case "security":
		return m.security.statusAt(now)
	case "mcp":
		return m.mcp.statusAt(now)
	case "network":
		return m.network.statusAt(now)
	case "installed":
		return m.installed.statusAt(now)
	case "routes":
		return m.routes.statusAt(now)
	case "telemetry":
		return m.telemetry.statusAt(now)
	case "service_secrets":
		return m.serviceBroker.statusAt(now)
	case "secrets_broker":
		return m.secretsBroker.statusAt(now)
	case "catalog":
		return m.catalog.statusAt(now)
	case "instances":
		return m.instances.statusAt(now)
	default:
		return ""
	}
}

func (p operatorPageState[T]) statusAt(now time.Time) string {
	return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
}
