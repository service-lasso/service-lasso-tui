package app

import "github.com/service-lasso/service-lasso-tui/internal/api"

// editorControls describes only the active owner's declared operations. The
// domain handler remains responsible for the typed value and preview contract.
func (m operatorModel) editorControls() []operatorBinding {
	var result []operatorBinding
	add := func(label string, keys ...string) { result = append(result, operatorBinding{keys, label}) }
	switch {
	case m.logSearchDraft != nil:
		add("Search cursor", "home", "end", "delete")
	case m.registerForm != nil:
		if !m.loading && !m.registerForm.Sent && (m.registerForm.Preview != nil || m.registerForm.Field > 0) {
			add("Erase character", "ctrl+h")
		}
	case m.catalogInstall != nil:
		if !m.loading && !m.catalogInstall.Sent && m.catalogInstall.Preview != nil {
			add("Erase character", "ctrl+h")
		}
	case m.configHistory.Restore != nil:
		if !m.loading && !m.configHistory.Restore.Sent {
			add("Erase character", "ctrl+h")
		}
	case m.pinnedRelease != nil:
		f := m.pinnedRelease
		if !f.Busy && !f.Installing && f.InstalledTag == "" && f.CandidateTag != "" {
			add("Erase character", "ctrl+h")
		}
	case !m.draft.Sent && !m.draft.Retired && !m.loading && (m.draft.Dirty || m.draft.Preview != nil):
		d := m.draft
		if d.Action == "setup_step_run" && d.Preview == nil {
			add("Inspect setup declaration", "alt+pgup", "alt+pgdown", "alt+home")
			if d.SetupReview {
				return result
			}
		}
		if !d.ReferenceMode {
			add("Move editor cursor", "left", "right", "up", "down", "home", "end")
			add("Erase character", "backspace", "delete")
		}
		if d.Preview != nil {
			add("Inspect confirmation preview", "alt+pgup", "alt+pgdown", "alt+home")
			add("Clear phrase", "ctrl+u")
			return result
		}
		if m.literalEditorInputAllowed() {
			add("Insert newline", "ctrl+n")
			add("Insert tab", "ctrl+t")
		}
		if d.ReferenceMode {
			add("Select payload reference", "tab", "shift+tab", "alt+n")
		} else {
			add("Insert newline", "ctrl+j")
			add("Insert tab", "ctrl+t")
			add("Clear field", "ctrl+u")
			if len(d.Fields) > 0 {
				add("Select field", "tab", "shift+tab")
				if d.FieldIndex >= 0 && d.FieldIndex < len(d.Fields) && len(api.OperatorConstraintChoices(d.Fields[d.FieldIndex])) > 0 {
					add("Select declared choice", "alt+n")
				}
			}
		}
		if d.Payload != nil && !d.ReferenceMode {
			focuses := d.Payload.focuses()
			if d.PayloadIndex >= 0 && d.PayloadIndex < len(focuses) {
				focus := focuses[d.PayloadIndex]
				node := focus.Node
				add("Select payload field", "tab", "shift+tab")
				if node.Present && node.Schema.Constraints.Enum != nil {
					add("Inspect declared choice", "alt+pgup", "alt+pgdown", "alt+home")
				}
				if node.Present && node.Variant == "object" && node.Schema.Constraints.Enum == nil {
					add("Select property", "alt+s")
				}
				if !node.Required {
					add("Toggle optional field", "alt+u")
				}
				if node.Schema.Constraints.Enum == nil {
					add("Select field type", "alt+v")
				}
				if node.Schema.Constraints.Enum != nil || node.Variant == "boolean" {
					add("Select declared choice", "alt+n")
				}
				if node.Present && node.Variant == "array" && node.Schema.Constraints.Enum == nil {
					add("Add array item", "alt+a")
				}
				if focus.Parent != nil && focus.Parent.Variant == "array" && focus.Item >= 0 {
					add("Remove array item", "alt+d")
				}
			}
		}
		if m.editingRoot() {
			add("Root access mode", "alt+w")
			add("Root visibility", "alt+h")
			add("Root protection", "alt+b")
		}
		if d.Action == "setup_step_run" {
			add("Include manual steps", "alt+m")
			add("Force setup", "ctrl+f")
		}
		if d.Action == "declared_action_run" {
			if d.PayloadPolicy.References {
				add("Select payload reference", "alt+p")
			}
			add("Mixed reference overlay", "alt+m")
			add("Omit payload reference", "alt+o")
			if d.Payload != nil {
				add("Toggle inline payload", "alt+i")
			}
		}
		if d.Action == "service_meta_patch" {
			add("Edit service position", "alt+l")
		}
		if d.InboxRow != nil {
			add("Toggle notice visibility", "alt+v")
		}
		if d.QueueRow != nil {
			add("Acknowledge queue item", "alt+a")
			add("Defer queue item", "alt+q")
		}
		if d.Action == "config_patch" {
			add("Select field", "alt+f")
			add("Select collection", "alt+k")
			add("Unset field", "alt+u")
			if d.Catalog != nil {
				add("Select collection slot", "alt+s")
				add("Select replacement target", "alt+t")
				add("Select source", "alt+r")
				add("Remove collection entry", "alt+d")
			} else if len(d.Fields) > 0 && d.FieldIndex >= 0 && d.FieldIndex < len(d.Fields) {
				switch d.Fields[d.FieldIndex].Type {
				case "file_entry", "template_entry", "root_entry":
					add("Select replacement target", "alt+t")
					add("Select source", "alt+r")
				}
			}
		}
	}
	return result
}
