package app

import (
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

// The Phase 0 keymap is deliberately scoped. Owner handlers still enforce their
// request/confirmation contracts; labels and dispatch admission share this list.
type operatorBinding struct {
	Keys  []string
	Label string
}

func (m operatorModel) scopedBindings() []operatorBinding {
	var bindings []operatorBinding
	add := func(label string, keys ...string) { bindings = append(bindings, operatorBinding{keys, label}) }
	level := m.navigationLevel()
	if level == 3 {
		add("Esc back", "esc")
		if m.navigationRetainedStatus() {
			add("r status", "r")
		} else if m.navigationInspection != "" {
			if m.navigationInspectionAction == "instance" {
				add("Enter connect", "enter")
			}
		} else if m.journey == "config" && m.configHistory.Diff != nil && m.configHistory.Restore == nil {
			if !m.loading {
				add("r Restore", "r")
			}
		} else if m.terminal == nil {
			if !m.loading {
				if m.draft.Action == "config_patch" && m.draft.Dirty && m.draft.Preview == nil && !m.draft.Sent && !m.draft.Retired {
					add("Enter review all changes", "enter")
					add("Alt+Enter stage", "alt+enter")
				} else {
					add("Enter continue", "enter")
				}
			}
			if m.taskTextFocused() {
				add("←/→ cursor", "left", "right")
				add("Backspace", "backspace")
			}
			if m.quotedPayloadInputAllowed() || m.logSearchDraft != nil || m.catalogInstall != nil && !m.catalogInstall.Sent || m.registerForm != nil && !m.registerForm.Sent || m.configHistory.Restore != nil && !m.configHistory.Restore.Sent {
				add("Ctrl+V quote", "ctrl+v")
			}
		}
	} else {
		if level == 1 {
			add("←/→ / 1–6 views", "left", "right", "1", "2", "3", "4", "5", "6")
		} else {
			if len(m.navigationSections()) > 1 {
				add("←/→/letters sections", "left", "right")
			}
			add("Esc back", "esc")
		}
		if level == 1 || m.navigationItem == "" {
			add("↑/↓ rows", "up", "down", "j", "k", "home", "end", "pgup", "pgdown")
		}
		if !m.loading && m.pageSelectionCurrent() && !m.formReadFailed() && m.row >= 0 && m.row < m.rowCount() {
			if level == 1 {
				add("Enter open", "enter")
			} else {
				add("Enter task", "enter")
			}
		}
		add("F5/Ctrl+R refresh", "f5", "ctrl+r")
		// r is compatibility input except Backups, whose original handler restores.
		add("", "r")
		if level == 1 && m.journey == "instances" {
			add("Alt+C profile", "alt+c")
		}
		if len(operatorFilterValues(m.journey)) > 1 {
			label := "f filter"
			if m.journey == "logs" {
				label = "f Stream"
			}
			add(label, "f")
		}
		if m.journey == "overview" && m.focus == 1 {
			add("F Favorites", "F")
			if m.operation == nil {
				add("Space pause", " ")
			}
		}
		next := m.nextCursor()
		if m.journey == "config" && m.configTab == 1 {
			next = m.configHistory.Next
			if m.configHistory.Diff != nil {
				next = nil
			}
		}
		if !m.loading && next != nil {
			add("n next page", "n")
		}
		if m.journey == "logs" && m.focus == 1 && !m.loading {
			add("/ Search", "/")
		}
		if level == 2 {
			if m.journey == "config" {
				if !m.loading {
					label := "h Backups"
					if m.configTab == 1 {
						label = "h Config"
					}
					add(label, "h")
				}
				if m.configTab == 1 && !m.loading && (m.configHistoryBackup() != nil || m.configHistory.Diff != nil) {
					add("r Restore", "r")
				}
			}
			if m.journey == "logs" && m.focus == 1 {
				if m.service != "" {
					add("w Follow", "w")
				}
			}
			if m.focus == 1 && !m.loading && m.pageSelectionCurrent() && !m.formReadFailed() && !m.mutationBlocked() && !(m.journey == "config" && m.configTab == 1) {
				switch m.journey {
				case "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
					add("e edit", "e")
				}
			}
		}
	}
	if (level == 2 || m.navigationRetainedStatus()) && m.canReviewCancellation() {
		add("C cancel", "C", "c")
	}
	if (level != 3 || m.navigationRetainedStatus()) && !m.mutationBlocked() && m.operation != nil && m.operation.Operation.CanClear() && !m.legacyRecord {
		add("x clear settled", "x")
	}
	return bindings
}
func (m operatorModel) bindingAllowed(key string) bool {
	for _, binding := range m.scopedBindings() {
		for _, candidate := range binding.Keys {
			if key == candidate {
				return true
			}
		}
	}
	return false
}
func (m operatorModel) navigationFooter() string {
	var labels []string
	for _, binding := range m.scopedBindings() {
		if binding.Label != "" {
			labels = append(labels, binding.Label)
		}
	}
	return strings.Join(labels, " · ")
}

// Wrap between whole key/label groups, never through a key or a label.
func operatorWrapHints(text string, width int) []string {
	var lines []string
	line := ""
	for _, group := range strings.Split(text, " · ") {
		if line != "" && ansi.StringWidth(line+" · "+group) > width {
			lines = append(lines, line)
			line = ""
		}
		if line != "" {
			line += " · "
		}
		line += group
	}
	if line != "" {
		lines = append(lines, line)
	}
	return lines
}
func (m operatorModel) footerLines(width int) []string {
	return append(operatorWrapHints(m.navigationFooter(), width), operatorWrapHints(m.operatorGlobalHints(), width)...)
}
func (m operatorModel) shellFooterLines() []string {
	width := m.width
	if width >= 80 {
		width -= 4
	}
	return m.footerLines(max(1, width))
}

// Preserve presentation only. Invalidation retires old admission and every read
// uses the same client, context and original selected service as the old r path.
func (m *operatorModel) refreshScopedRead() tea.Cmd {
	if m.discovery == nil {
		if m.bootInFlight {
			return nil
		}
		m.invalidate()
		m.bootInFlight = true
		return m.bootstrap()
	}
	row, scroll, tab := m.row, m.scroll, m.configTab
	m.invalidate()
	m.row, m.scroll, m.configTab = row, scroll, tab
	var cmd tea.Cmd
	if m.journey == "config" && tab == 1 {
		cmd = m.loadConfigHistory(nil)
	} else {
		cmd = m.load(nil)
	}
	return tea.Batch(cmd, m.refreshTerminalState(true))
}
