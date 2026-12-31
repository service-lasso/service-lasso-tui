package app

import (
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
)

// The Phase 0 keymap is deliberately scoped. Owner handlers still enforce their
// request/confirmation contracts; labels and dispatch admission share this list.
type operatorBinding struct {
	Keys     []string
	Label    string
	NoFooter bool
}

func (m operatorModel) bindingDeclarations() []operatorBinding {
	// Help describes the underlying owner, whose text focus resumes on Escape.
	m.helpOpen = false
	var bindings []operatorBinding
	add := func(label string, keys ...string) {
		bindings = append(bindings, operatorBinding{Keys: keys, Label: label})
	}
	withoutFooter := func(label string, keys ...string) {
		bindings = append(bindings, operatorBinding{Keys: keys, Label: label, NoFooter: true})
	}
	level := m.navigationLevel()
	if m.railFocused && level == 1 {
		add("↑/↓ tree", "up", "down", "j", "k", "home", "end")
		add("Enter open/stay", "enter")
		add("→ expand/open/stay", "right")
		add("← collapse", "left")
		if len(m.navigationPeers()) > 1 {
			withoutFooter("[/] subviews", "[", "]")
		}
		add("Tab panels", "tab", "shift+tab")
		withoutFooter("Esc main", "esc")
		withoutFooter("F5/Ctrl+R refresh", "f5", "ctrl+r")
		withoutFooter("1–6 views", "1", "2", "3", "4", "5", "6")
		add("Ctrl+Enter open+focus Main", "ctrl+enter")
		return bindings
	}
	if m.railFocused && level == 2 && m.service != "" {
		add("↑/↓ tree", "up", "down", "j", "home", "end")
		add("Enter open/stay", "enter")
		add("→ expand/open/stay", "right")
		add("← collapse", "left")
		add("Tab panels", "tab", "shift+tab")
		add("Esc back", "esc")
		withoutFooter("F5/Ctrl+R refresh", "f5", "ctrl+r")
		for _, section := range operatorServiceSections {
			withoutFooter(section.Key+" "+section.Label, section.Key)
		}
		add("Ctrl+Enter open+focus Main", "ctrl+enter")
		return bindings
	}
	if level == 3 {
		if m.pinnedRelease == nil || !m.pinnedRelease.Busy {
			add("Esc back", "esc")
		}
		switch {
		case m.logViewer.Active:
			if m.logViewer.Search != nil {
				add("Enter find", "enter")
				add("←/→ cursor", "left", "right")
				add("Home/End", "home", "end")
				add("Backspace", "backspace", "ctrl+h")
				add("Delete", "delete")
				add("Ctrl+U clear", "ctrl+u")
				add("Ctrl+V quote", "ctrl+v")
			} else {
				label := "f Follow"
				if m.followLogs {
					label = "f Pause"
				}
				add(label, "f")
				add("/ Find", "/")
				add("n/N match", "n", "N")
				add("w Wrap", "w")
				add("T Timestamps", "T")
				add("s Stream", "s")
				add("g Top / G Tail", "g", "G")
				add("↑/↓ PgUp/PgDn", "up", "down", "j", "k", "pgup", "pgdown")
				if m.logCopyAvailable() {
					add("y Copy line", "y")
				}
			}
		case m.reloadShortcutPending:
			// The original availability read owns this nonexecutable task.
		case m.cancelReviewID != "":
			add("y confirm cancel", "y")
		case m.navigationRetainedStatus():
			if m.fleetRestartReady() {
				add("Enter review Start all", "enter")
			}
			add("r status", "r")
		case m.navigationInspection != "":
			if m.navigationInspectionAction == "instance" {
				add("Enter connect", "enter")
			}
		case m.declaredReadReview:
			add("↑/↓ inspect", "up", "down")
			add("Alt+PgUp/PgDn inspect", "alt+pgup", "alt+pgdown")
			add("Alt+Home back", "alt+home")
			add("", "r")
		case m.journey == "config" && m.configHistory.Diff != nil && m.configHistory.Restore == nil:
			if m.configRestoreAvailable(m.configHistory.Diff.RevisionID) {
				add("B Restore", "B")
			}
		case m.terminal != nil:
			// The managed terminal renders its own custody-specific controls.
		case m.pinnedRelease != nil:
			f := m.pinnedRelease
			if !f.Busy && !f.Installing && f.InstalledTag == "" && f.CandidateTag != "" {
				add("Enter install", "enter")
				add("Backspace", "backspace")
				add("Ctrl+U clear", "ctrl+u")
				add("Ctrl+V quote", "ctrl+v")
			}
		case m.catalogInstall != nil:
			if !m.catalogInstall.Sent && m.catalogInstall.Preview != nil && !m.loading {
				add("Enter confirm", "enter")
				add("Backspace", "backspace")
				add("Ctrl+V quote", "ctrl+v")
			}
		case m.registerForm != nil:
			f := m.registerForm
			if !f.Sent && !m.loading {
				if f.Preview != nil {
					add("Enter confirm", "enter")
					add("Ctrl+U clear", "ctrl+u")
				} else {
					add("Enter next", "enter")
					add("Tab fields", "tab", "shift+tab")
					if f.Field == 0 {
						add("←/→ repository", "left", "right", "up", "down")
					}
				}
				if f.Preview != nil || f.Field > 0 {
					add("Backspace", "backspace")
				}
				add("Ctrl+V quote", "ctrl+v")
			}
		case m.configHistory.Restore != nil:
			if !m.configHistory.Restore.Sent && !m.loading {
				if m.configHistory.Restore.Plan != nil {
					add("Enter confirm", "enter")
				}
				add("Backspace", "backspace")
				add("Ctrl+U clear", "ctrl+u")
				add("Ctrl+V quote", "ctrl+v")
			}
		case m.logSearchDraft != nil:
			add("Enter search", "enter")
			add("←/→ cursor", "left", "right")
			add("Backspace", "backspace")
			add("Ctrl+U clear", "ctrl+u")
			add("Ctrl+V quote", "ctrl+v")
		case m.draft.Sent:
			if !m.loading {
				add("r status", "r")
			}
		case m.draft.Dirty || m.draft.Preview != nil:
			if !m.loading && !m.draft.Retired {
				if m.draft.Action == "setup_step_run" && m.draft.SetupReview && m.draft.Preview == nil {
					add("Alt+PgUp/PgDn inspect", "alt+pgup", "alt+pgdown")
					add("Alt+Home back", "alt+home")
					add("Ctrl+F force", "ctrl+f")
					add("Alt+M manual", "alt+m")
				} else {
					if m.draft.Action == "config_patch" && m.draft.Preview == nil {
						add("Enter review all changes", "enter")
						add("Alt+Enter stage and return", "alt+enter")
					} else if m.draft.Preview != nil {
						add("Enter confirm", "enter")
					} else {
						add("Enter continue", "enter")
					}
					if m.taskTextFocused() {
						add("←/→ cursor", "left", "right")
						add("Backspace", "backspace")
					}
					if m.quotedPayloadInputAllowed() {
						add("Ctrl+V quote", "ctrl+v")
					}
				}
			}
		}

	} else {
		add("Tab panels", "tab", "shift+tab")
		if level == 1 {
			withoutFooter("1–6 views", "1", "2", "3", "4", "5", "6")
		} else {
			if len(m.navigationSections()) > 1 {
				for _, section := range m.navigationSections() {
					add("", section.Key)
				}
			}
			add("Esc back", "esc")
		}
		if level == 1 || m.navigationItem == "" {
			if level == 2 && m.service != "" {
				// k belongs to the service Secrets section at this level.
				add("↑/↓ rows", "up", "down", "j", "home", "end", "pgup", "pgdown")
			} else {
				add("↑/↓ rows", "up", "down", "j", "k", "home", "end", "pgup", "pgdown")
			}
		}
		if level == 2 && m.journey == "logs" && m.logViewerEnterAvailable() {
			add("Enter focus viewer", "enter")
		} else if m.localEnterAvailable() {
			if level == 1 {
				add("Enter open", "enter")
			} else {
				add("Enter task", "enter")
			}
		}
		add("F5/Ctrl+R refresh", "f5", "ctrl+r")
		if level == 2 && m.journey == "variables" {
			add("y Copy (restricted)", "y")
		}
		if m.stackWorkspaceAvailable() && !m.railFocused {
			add("z zoom", "z")
		}
		shortcutReadReady := !m.loading && !m.draft.Sent && (m.operation == nil || m.operation.Operation.CanClear()) && m.pageSelectionCurrent() && !m.formReadFailed() && !m.mutationBlocked()
		if shortcutReadReady && level == 1 && m.journey == "fleet" {
			add("A Start all", "A")
			add("Z Stop all", "Z")
			add("W Restart all", "W")
			add("O Reload runtime", "O")
			add("U Autostart", "U")
		}
		if shortcutReadReady && (level == 2 && m.service != "" || level == 1 && m.journey == "overview" && m.stackServiceOpenAvailable()) {
			add("S Start", "S")
			add("X Stop", "X")
			add("R Restart", "R")
			add("L Reload", "L")
			add("D Remove", "D")
		}
		if shortcutReadReady && m.approveShortcutAvailable() {
			add("A Approve publisher", "A")
		}
		if shortcutReadReady && m.journey == "overview" && m.focus == 1 {
			add("* Favorite", "*")
		}
		if shortcutReadReady && m.filteredRowAvailable() && m.service == "" && m.journey == "inbox" {
			add("m Mark read", "m")
			add("H Hide/show", "H")
		}
		if shortcutReadReady && m.filteredRowAvailable() && m.service == "" && m.journey == "queue" {
			add("P Run plan", "P")
			add("K Acknowledge", "K")
			add("Y Defer", "Y")
		}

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
			label := "F Favorites"
			if m.favoritesOnly {
				label = "F All services"
			}
			add(label, "F")
			if m.operation == nil {
				label := "Space Pause"
				if m.overviewPaused {
					label = "Space Resume"
				}
				add(label, " ")
			}
		}
		next := m.nextCursor()
		if m.journey == "config" && m.configTab == 1 {
			next = nil
			if m.configHistoryContinuationAvailable() {
				next = m.configHistory.Next
			}
		}
		if !m.loading && next != nil {
			add("n next page", "n")
		}
		if m.journey == "logs" && m.focus == 1 && !m.loading {
			add("/ Search", "/")
		}
		if level == 2 {
			if m.journey == "detail" {
				add("t Terminal", "t")
			}
			if m.journey == "config" && m.configTab == 1 {
				if backup := m.configHistoryBackup(); backup != nil && m.configRestoreAvailable(backup.RevisionID) {
					add("B Restore", "B")
				}
			}

			if m.focus == 1 && m.canStartLocalEdit() && !(m.journey == "config" && m.configTab == 1) {
				switch m.journey {
				case "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
					if m.service == "" {
						add("e edit", "e")
					}
				}
			}
		}
	}
	if !m.railFocused && (level == 2 || level == 1 && m.journey == "overview" || m.navigationRetainedStatus()) && m.canReviewCancellation() {
		add("C cancel", "C")
	}
	if !m.railFocused && (level != 3 || m.navigationRetainedStatus()) && !m.mutationBlocked() && m.operation != nil && m.operation.Operation.CanClear() && !m.legacyRecord {
		add("x clear settled", "x")
	}
	return bindings
}

// L1 descent and read-only L2 inspection need a current row. Editing routes
// use the same admission predicate as beginEdit, rather than promising a task
// for an unavailable or read-only selected action.
func (m operatorModel) localEnterAvailable() bool {
	if m.navigationLevel() < 3 && !m.filteredRowAvailable() {
		return false
	}
	if m.loading || !m.pageSelectionCurrent() || m.formReadFailed() {
		return false
	}
	if m.cancelShortcutID != "" {
		return m.canReviewCancellation()
	}
	if m.serviceShortcutAction != "" || m.activityShortcutAction != "" {
		return !m.mutationBlocked()
	}
	if m.row < 0 || m.row >= m.rowCount() {
		return false
	}
	if m.navigationLevel() == 1 && m.journey == "overview" && m.focus == 1 {
		return m.stackServiceOpenAvailable()
	}
	if m.navigationLevel() != 2 {
		return true
	}
	if m.journey == "config" && m.configTab == 1 {
		return m.configHistoryBackup() != nil
	}
	switch m.journey {
	case "service_access", "service_secrets":
		return false
	case "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
		return m.canStartLocalEdit()
	}
	return true
}

func (m operatorModel) scopedBindings() []operatorBinding {
	m.helpOpen = false
	var result []operatorBinding
	for _, binding := range m.bindings().ForScope(m.keyScope()) {
		if binding.Kind != Global && (binding.Footer || binding.Help == "") {
			if enabled, _ := binding.Enabled(m); enabled {
				result = append(result, operatorBinding{Keys: binding.Keys.Keys(), Label: binding.Help})
			}
		}
	}
	return result
}
func (m operatorModel) bindingAllowed(candidate string) bool {
	m.helpOpen = false
	for _, binding := range m.bindings().ForScope(m.keyScope()) {
		if enabled, _ := binding.Enabled(m); enabled {
			for _, key := range binding.Keys.Keys() {
				if candidate == key {
					return true
				}
			}
		}
	}
	return false
}
func (m operatorModel) navigationFooter() string {
	m.helpOpen = false
	return m.bindings().ForScope(m.keyScope()).Footer(m, false)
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
	// A retained Reload keeps only its return frame during an owner-local status
	// read. Invalidation still retires every pending availability/preview intent.
	var reloadOrigin *operatorNavigationFrame
	if m.navigationRetainedStatus() {
		reloadOrigin = m.reloadShortcutOrigin
	}
	if m.discovery == nil {
		if m.bootInFlight {
			return nil
		}
		m.invalidate()
		m.reloadShortcutOrigin = reloadOrigin
		m.bootInFlight = true
		return m.bootstrap()
	}
	row, scroll, tab := m.row, m.scroll, m.configTab
	m.invalidate()
	m.reloadShortcutOrigin = reloadOrigin
	m.row, m.scroll, m.configTab = row, scroll, tab
	var cmd tea.Cmd
	if m.journey == "config" && tab == 1 {
		cmd = m.loadConfigHistory(nil)
	} else {
		cmd = m.load(nil)
	}
	return tea.Batch(cmd, m.refreshTerminalState(true))
}
