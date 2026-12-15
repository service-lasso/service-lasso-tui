package app

// Shared start eligibility for local draft hints and beginEdit. The existing
// draft builder and Core remain responsible for binding and execution authority.
func (m operatorModel) canStartDraft() bool {
	if !m.pageSelectionCurrent() || m.formReadFailed() || m.mutationBlocked() || m.draft.Sent || m.loading || m.discovery == nil || !m.binding.Valid() || m.operation != nil && !m.operation.Operation.CanClear() || m.row < 0 {
		return false
	}
	switch m.journey {
	case "lifecycle":
		if m.selectedCombinedDeclaredAction() {
			return m.declaredActionOwner().canStartDraft()
		}
		if m.lifecycle == nil || !m.lifecycle.Availability.Available || m.row >= len(m.lifecycle.Capabilities) || !m.lifecycle.Capabilities[m.row].Availability.Available {
			return false
		}
		for _, binding := range m.lifecycle.MutationBindings {
			if binding.ActionID == m.lifecycle.Capabilities[m.row].ID && binding.Availability.Available && binding.ExpectedRevision != nil && *binding.ExpectedRevision != "" {
				return true
			}
		}
		return false
	case "config":
		if m.config == nil || !m.config.Availability.Available || m.configTab == 1 {
			return false
		}
		if m.row < len(m.config.Fields) {
			f := m.config.Fields[m.row]
			return !f.Readonly && f.Availability.Available
		}
		i := m.row - len(m.config.Fields)
		return i < len(m.config.Catalogs) && !m.config.Catalogs[i].Readonly && m.config.Catalogs[i].Availability.Available && len(m.config.Catalogs[i].Slots) > 0
	case "setup":
		return m.setup != nil && m.setup.Availability.Available && m.row < len(m.setup.Steps) && m.setup.Steps[m.row].Availability.Available && m.setup.Steps[m.row].ExpectedRevision != nil
	case "declared_actions":
		return m.actions != nil && m.actions.Availability.Available && m.row < len(m.actions.Actions) && m.actions.Actions[m.row].Availability.Available && m.actions.Actions[m.row].ExpectedRevision != nil
	case "removal":
		return m.removal != nil && m.removal.Availability.Available && m.removal.ExpectedRevision != nil
	case "updates":
		return m.updates != nil && m.row <= 2 && (m.row < 2 || m.updates.Availability.Available && m.updates.CandidateID != nil && m.updates.ExpectedRevision != nil)
	case "fleet":
		rows := m.fleetBindings()
		return m.fleet != nil && m.fleet.Availability.Available && m.row < len(rows) && rows[m.row].Availability.Available && rows[m.row].ExpectedRevision != nil
	case "recovery":
		return m.recovery != nil && !m.recoveryHistory.Stale && m.row == 0 && m.recovery.Doctor.Availability.Available && m.recovery.Doctor.ExpectedRevision != nil
	case "queue":
		return !m.queue.Stale && m.row < len(m.queue.Rows) && (m.queue.Rows[m.row].Status == "open" || m.queue.Rows[m.row].Status == "deferred")
	case "inbox":
		return !m.inbox.Stale && m.row < len(m.inbox.Rows)
	case "metadata":
		observation, ok := m.metadataCurrent[m.service]
		return m.meta != nil && m.meta.Availability.Available && m.meta.SourceRevision != nil && m.row <= 1 && ok && observation.Err == nil && observation.Key.Connection == m.epoch && observation.Key.Binding == m.binding && observation.Key.Generation != ""
	}
	return false
}

// Pinned client checks share their original readiness guard with both entry
// keys. They are read-only checks, not ordinary lifecycle mutation drafts.
func (m operatorModel) canStartPinnedRelease() bool {
	return m.focus == 1 && m.pageSelectionCurrent() && !m.formReadFailed() && !m.mutationBlocked() && !m.loading && m.discovery != nil && m.binding.Valid() && !m.draft.Dirty && !m.draft.Sent && (m.operation == nil || m.operation.Operation.CanClear())
}
func (m operatorModel) canStartLocalEdit() bool {
	if m.pinnedReleaseRow() {
		return m.canStartPinnedRelease()
	}
	return m.canStartDraft()
}
