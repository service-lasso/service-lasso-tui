package app

// Admin projections enforce authorization on their own HTTP routes and have
// no entries in Core's closed discovery capability catalog.
func operatorAdminJourney(journey string) bool {
	switch journey {
	case "runtime", "admin_variables", "service_access", "service_secrets", "security", "mcp", "network", "installed", "routes", "telemetry", "secrets_broker", "catalog", "register", "instances":
		return true
	default:
		return false
	}
}

func (m *operatorModel) adminReadFailed(err error) bool {
	switch m.journey {
	case "runtime":
		m.errorText = "Runtime read unavailable. Press F5/Ctrl+R to retry."
		m.adminRuntime = nil
		m.adminRuntimeStale = true
	case "admin_variables":
		m.errorText = "Global Variables inventory not reported by Core (Core #2161)."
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
	switch m.journey {
	case "runtime":
		if m.adminRuntime != nil {
			return "Source: operator/v2 stack-runtime · observed " + m.adminRuntime.ObservedAt
		}
		return ""
	case "admin_variables":
		return "Global Variables inventory not reported by Core."
	case "service_access":
		return m.serviceSecurity.status()
	case "security":
		return m.security.status()
	case "mcp":
		return m.mcp.status()
	case "network":
		return m.network.status()
	case "installed":
		return m.installed.status()
	case "routes":
		return m.routes.status()
	case "telemetry":
		return m.telemetry.status()
	case "service_secrets":
		return m.serviceBroker.status()
	case "secrets_broker":
		return m.secretsBroker.status()
	case "catalog":
		return m.catalog.status()
	case "instances":
		return m.instances.status()
	default:
		return ""
	}
}

func (p operatorPageState[T]) status() string {
	return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows))
}
