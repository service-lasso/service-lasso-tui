package app

// taskTextFocused describes the active editor, not merely L3 depth. Read-only
// review, loading and retained request custody must not acquire input authority.
func (m operatorModel) taskTextFocused() bool {
	if m.helpOpen || m.palette != nil || m.cancelReviewID != "" || m.navigationTasksRetired {
		return false
	}
	if m.listFilterCurrent() && m.listFilter.Focused {
		return true
	}
	if m.logViewer.Active && m.logViewer.Search != nil {
		return true
	}
	if m.logSearchDraft != nil {
		return true
	}
	if m.loading {
		return false
	}
	if f := m.registerForm; f != nil {
		return !f.Sent && (f.Preview != nil || f.Field > 0)
	}
	if f := m.catalogInstall; f != nil {
		return !f.Sent && f.Preview != nil
	}
	if f := m.configHistory.Restore; f != nil {
		return !f.Sent
	}
	if f := m.pinnedRelease; f != nil {
		return !f.Busy && !f.Installing && f.InstalledTag == "" && f.CandidateTag != ""
	}
	d := m.draft
	if !d.Dirty || d.Sent || d.Retired || d.SetupReview || d.PreviewReview || d.Review || d.ReferenceMode {
		return false
	}
	if d.Preview != nil {
		return true
	}
	if d.Payload != nil {
		rows := d.Payload.focuses()
		if d.PayloadIndex < 0 || d.PayloadIndex >= len(rows) {
			return false
		}
		node := rows[d.PayloadIndex].Node
		return node.Present && node.Schema.Constraints.Enum == nil && node.Variant != "object" && node.Variant != "array" && node.Variant != "null" && node.Variant != "boolean"
	}
	if d.Catalog != nil && d.Catalog.Type == "template_entry" {
		return false
	}
	if len(d.Fields) > 0 {
		if d.FieldIndex < 0 || d.FieldIndex >= len(d.Fields) {
			return false
		}
		field := d.Fields[d.FieldIndex]
		return !field.Readonly && field.Availability.Available && field.Type != "template_entry"
	}
	return true
}

func (m operatorModel) operatorGlobalHints() string {
	if m.discardQuitReview {
		return "y Discard and quit · N/Esc Keep draft · Ctrl+C Quit"
	}
	return m.bindings().ForScope(m.keyScope()).Footer(m, true)

}

func (m operatorModel) discardQuitView() string {
	lines := []string{"Service Lasso operator/v2", m.navigationBreadcrumb(), "Quit review", "Discard draft and quit? y/N", "Draft remains unchanged until exit.", m.operatorGlobalHints()}
	visible := operatorShellViewport(lines, m.height, 3, []int{3, 5, 1, 0, 2}, 5, -1)
	return m.operatorShell(visible)
}
