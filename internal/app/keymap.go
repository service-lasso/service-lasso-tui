package app

import (
	"fmt"
	"strings"

	"github.com/charmbracelet/bubbles/key"
	tea "github.com/charmbracelet/bubbletea"
)

type BindingKind uint8

const (
	Global BindingKind = iota
	Nav
	Action
	Tool
)

type ScopeLevel uint8

const (
	Level1 ScopeLevel = iota + 1
	Level2
	Level3
)

// Scope identifies the current owner; it contains no API authority or input values.
type Scope struct {
	Level                                 ScopeLevel
	View, Subtab, ItemKind, Section, Task string
	TextFocused                           bool
}

func L1(view, subtab string) Scope { return Scope{Level: Level1, View: view, Subtab: subtab} }
func L2(itemKind, section string) Scope {
	return Scope{Level: Level2, ItemKind: itemKind, Section: section}
}
func L3(task string, textFocused bool) Scope {
	return Scope{Level: Level3, Task: task, TextFocused: textFocused}
}

type Binding struct {
	Keys        key.Binding
	Help, Group string
	Kind        BindingKind
	Scope       Scope
	Enabled     func(operatorModel) (bool, string)
	Run         func(*operatorModel) tea.Cmd
	Footer      bool
	runKeys     map[string]func(*operatorModel) tea.Cmd
}
type Bindings []Binding
type BindingGroup struct {
	Name     string
	Bindings Bindings
}

func (bindings Bindings) ForScope(scope Scope) Bindings {
	var result Bindings
	for _, binding := range bindings {
		if binding.Scope == scope {
			result = append(result, binding)
		}
	}
	return result
}
func (bindings Bindings) Match(scope Scope, msg tea.KeyMsg) (Binding, bool) {
	if msg.Paste || msg.Type == tea.KeyRunes && len(msg.Runes) != 1 {
		return Binding{}, false
	}
	for _, binding := range bindings.ForScope(scope) {
		if key.Matches(msg, binding.Keys) {
			if scope.Task == "help" && binding.Help == "↑/↓ PgUp/PgDn scroll help" {
				binding.Run = func(m *operatorModel) tea.Cmd {
					limit := m.helpMaxOffset()
					m.helpOffset = min(max(0, m.helpOffset), limit)
					step := 1
					if strings.HasPrefix(msg.String(), "pg") {
						step = max(1, m.height-4)
					}
					switch msg.String() {
					case "up", "pgup":
						m.helpOffset = max(0, m.helpOffset-step)
					case "down", "pgdown":
						m.helpOffset += step
					case "home":
						m.helpOffset = 0
					case "end":
						m.helpOffset = limit
					}
					m.helpOffset = min(max(0, m.helpOffset), limit)
					return nil
				}
			}
			if binding.runKeys != nil {
				binding.Run = binding.runKeys[msg.String()]
			}
			if binding.Run == nil {
				binding.Run = ownedKey(msg)
			}
			return binding, true
		}
	}
	return Binding{}, false
}
func (bindings Bindings) Grouped() []BindingGroup {
	var result []BindingGroup
	for _, group := range []string{"Navigation", "Actions", "Tools", "Global"} {
		entry := BindingGroup{Name: group}
		for _, binding := range bindings {
			if binding.Group == group {
				entry.Bindings = append(entry.Bindings, binding)
			}
		}
		if len(entry.Bindings) > 0 {
			result = append(result, entry)
		}
	}
	return result
}
func (bindings Bindings) Footer(m operatorModel, globals bool) string {
	var labels []string
	for _, group := range bindings.Grouped() {
		for _, binding := range group.Bindings {
			enabled, _ := binding.Enabled(m)
			if enabled && binding.Footer && (binding.Kind == Global) == globals && binding.Help != "" {
				labels = append(labels, binding.Help)
			}
		}
	}
	return strings.Join(labels, " · ")
}
func (m operatorModel) keyScope() Scope {
	if m.discardQuitReview {
		return L3("discard-quit", false)
	}
	if m.settingsOpen && !m.helpOpen {
		return L3("settings", false)
	}
	if m.helpOpen {
		return L3("help", m.helpSearching)
	}
	if m.palette != nil {
		return L3("palette", true)
	}
	switch m.navigationLevel() {
	case 1:
		return L1(operatorRoots[operatorRoot(m.journey)], m.journey)
	case 2:
		kind := "service"
		if m.service == "" {
			kind = m.journey
		}
		section := m.journey
		if m.journey == "detail" {
			section = fmt.Sprintf("detail/%d", m.detailTab)
		}
		if m.journey == "config" {
			section = fmt.Sprintf("config/%d", m.configTab)
		}
		return L2(kind, section)
	default:
		task := m.navigationTaskLabel()
		switch {
		case m.listFilterCurrent() && m.listFilter.Focused:
			task = "list-filter"
		case m.configExternal != nil:
			task = "config-external"
		case m.logViewer.Active:
			task = "log-viewer"
			if m.logViewer.Search != nil {
				task = "log-viewer-search"
			}
		case m.terminal != nil:
			task = "terminal"
		case m.pinnedRelease != nil:
			task = "pinned-release"
		case m.catalogInstall != nil:
			task = "catalog-install"
		case m.registerForm != nil:
			task = "register"
		case m.logSearchDraft != nil:
			task = "log-search"
		case m.cancelReviewID != "":
			task = "cancel-review"
		case m.declaredReadReview:
			task = "declared-review"
		case m.configHistory.Restore != nil:
			task = "config-restore"
		case m.configHistory.Diff != nil:
			task = "config-diff"
		case m.navigationInspection != "":
			task = "inspection"
		}
		return L3(task, m.taskTextFocused())
	}
}
func alwaysEnabled(operatorModel) (bool, string) { return true, "" }
func ownedKey(msg tea.KeyMsg) func(*operatorModel) tea.Cmd {
	return func(m *operatorModel) tea.Cmd { next, cmd := m.runOwnedKey(msg); *m = next.(operatorModel); return cmd }
}
func (m operatorModel) bindings() Bindings {
	scope := m.keyScope()
	var result Bindings
	seen := map[string]bool{}
	add := func(help, group string, kind BindingKind, footer bool, enabled func(operatorModel) (bool, string), run func(*operatorModel) tea.Cmd, keys ...string) {
		// A specific owner declaration wins over an earlier generic alias.
		for _, candidate := range keys {
			if seen[candidate] {
				for i := range result {
					old := result[i].Keys.Keys()
					var keep []string
					for _, k := range old {
						if k != candidate {
							keep = append(keep, k)
						}
					}
					if len(keep) != len(old) {
						result[i].Keys.SetKeys(keep...)
					}
				}
			}
			seen[candidate] = true
		}
		binding := Binding{Keys: key.NewBinding(key.WithKeys(keys...), key.WithHelp(strings.Join(keys, "/"), help)), Help: help, Group: group, Kind: kind, Scope: scope, Enabled: enabled, Run: run, Footer: footer}
		if run == nil {
			binding.runKeys = map[string]func(*operatorModel) tea.Cmd{}
			for _, candidate := range keys {
				binding.runKeys[candidate] = m.commandForKey(candidate)
			}
			binding.Run = binding.runKeys[keys[0]]
		}
		result = append(result, binding)
	}
	ownerWithFooter := func(help string, allowFooter bool, keys ...string) {
		group, kind := "Tools", Tool
		for _, k := range keys {
			switch k {
			case "esc", "left", "right", "up", "down", "j", "k", "home", "end", "pgup", "pgdown", "1", "2", "3", "4", "5", "6", "[", "]":
				group, kind = "Navigation", Nav
			case "enter":
				if m.railFocused {
					group, kind = "Navigation", Nav
				} else {
					group, kind = "Actions", Action
				}
			case "e", "S", "X", "R", "L", "D", "C", "A", "Z", "W", "O", "U", "m", "H", "P", "K", "Y", "*", "c", "x":
				group, kind = "Actions", Action
			}
		}
		footer := allowFooter && help != "" && !strings.HasPrefix(help, "Editor ")
		if (m.width < 80 || m.height < 24) && (help == "S Start" || help == "X Stop" || help == "R Restart" || help == "L Reload" || help == "D Remove" || help == "* Favorite") {
			footer = false
		}
		if help == "" {
			for _, candidate := range keys {
				for _, section := range m.navigationSections() {
					if candidate == section.Key {
						help = section.Key + " " + section.Label
						group, kind = "Navigation", Nav
						break
					}
				}
			}
			if help == "" {
				help = "Compatibility " + strings.Join(keys, ", ")
			}
		}
		add(help, group, kind, footer, alwaysEnabled, nil, keys...)

	}
	owner := func(help string, keys ...string) {
		ownerWithFooter(help, true, keys...)
	}
	withoutFooter := func(help string, keys ...string) {
		ownerWithFooter(help, false, keys...)
	}
	extra := func(help string, keys ...string) {
		var missing []string
		for _, candidate := range keys {
			if !seen[candidate] {
				missing = append(missing, candidate)
			}
		}
		if len(missing) > 0 {
			owner(help, missing...)
		}
	}
	switch {
	case m.discardQuitReview:
		owner("y Discard and quit", "y")
		owner("N/Esc Keep draft", "N", "n", "esc")
	case m.settingsOpen && !m.helpOpen:
		for _, k := range []string{"esc", "up", "down", "left", "right", "enter", " "} {
			current := k
			add(map[string]string{"esc": "Esc back", "up": "↑/↓ select", "left": "←/→ change", "enter": "Enter change"}[k], "Navigation", Nav, k == "esc" || k == "up" || k == "left" || k == "enter", alwaysEnabled, func(m *operatorModel) tea.Cmd { return m.settingsKey(current) }, k)
		}
	case m.helpOpen:
		add("/ Search Help", "Tools", Tool, true, alwaysEnabled, func(m *operatorModel) tea.Cmd { m.helpSearching = true; m.helpOffset = 0; return nil }, "/")
		if m.navigationLevel() == 1 && m.palette == nil {
			add(", Settings", "Tools", Tool, true, alwaysEnabled, func(m *operatorModel) tea.Cmd { m.helpOpen = false; return m.beginSettings() }, ",")
		}
		add("↑/↓ PgUp/PgDn scroll help", "Navigation", Nav, true, alwaysEnabled, func(m *operatorModel) tea.Cmd { return nil }, "up", "down", "pgup", "pgdown", "home", "end")
		add("Esc / ? Close help", "Navigation", Nav, true, alwaysEnabled, func(m *operatorModel) tea.Cmd { m.helpOpen = false; return nil }, "esc", "?")
	case m.listFilterCurrent() && m.listFilter.Focused:
		owner("Enter accept filter", "enter")
		owner("Esc clear filter", "esc")
		owner("Backspace", "backspace", "ctrl+h")
		owner("Ctrl+U clear", "ctrl+u")
		owner("↑↓ matches", "up", "down", "pgup", "pgdown")
	case m.palette != nil:
		owner("↑↓ select", "up", "down")
		owner("Enter open", "enter")
		owner("Esc cancel", "esc")
		owner("Backspace", "backspace", "ctrl+h")
		owner("Ctrl+V quote", "ctrl+v")
	default:
		if m.navigationLevel() == 1 {
			add(", Settings", "Tools", Tool, !m.railFocused, alwaysEnabled, func(m *operatorModel) tea.Cmd { return m.beginSettings() }, ",")
		}
		for _, binding := range m.bindingDeclarations() {
			if binding.NoFooter {
				withoutFooter(binding.Label, binding.Keys...)
			} else {
				owner(binding.Label, binding.Keys...)
			}
		}
		if m.navigationLevel() == 2 && !seen["enter"] {
			add("Enter task", "Actions", Action, true, func(m operatorModel) (bool, string) {
				if m.localEnterAvailable() {
					return true, ""
				}
				return false, "Current read, permission, or operation custody does not allow this task"
			}, nil, "enter")
		}
		if m.navigationLevel() == 2 && m.service == "" && !seen["e"] && m.navigationItem == "" && !m.railFocused {
			switch m.journey {
			case "fleet", "recovery", "lifecycle", "config", "setup", "declared_actions", "updates", "metadata", "removal", "inbox", "queue":
				if !(m.journey == "config" && m.configTab == 1) {
					add("Edit selected item", "Actions", Action, false, func(m operatorModel) (bool, string) {
						if m.canStartLocalEdit() {
							return true, ""
						}
						return false, "Current read, permission, or operation custody does not allow editing"
					}, nil, "e")
				}
			}
		}
		if m.navigationLevel() < 3 && m.journey == "declared_actions" && !m.railFocused {
			owner("Alt+PgUp/PgDn inspect", "alt+pgup", "alt+pgdown")
		}
		if m.terminal != nil {
			owner("Ctrl+] Detach", "ctrl+]")
			label := "F2 Request input"
			if m.terminal.inputEnabled {
				label = "F2 Read-only"
			}
			add(label, "Tools", Tool, true, func(m operatorModel) (bool, string) {
				s := m.terminal
				if s != nil && (s.inputEnabled || !s.previewUntil.IsZero() || s.inputAllowed && !s.closed && !s.failed) {
					return true, ""
				}
				return false, "Core has not granted input access for this attachment"
			}, nil, "f2")
			if !m.terminal.previewUntil.IsZero() {
				owner("Enter Enable", "enter")
			}
		}
		if m.listFilterEligible() {
			add("/ Filter list", "Tools", Tool, m.width >= 80, alwaysEnabled, nil, "/")
		}
		if m.journey == "config" && m.configTab == 0 && m.navigationLevel() == 2 && !m.railFocused {
			add("E External YAML", "Actions", Action, true, func(m operatorModel) (bool, string) {
				if m.canStartConfigWorkspace() && len(configProjectionFields(*m.config)) > 0 {
					return true, ""
				}
				return false, "Current configuration has no admitted editable scalar projection"
			}, nil, "E")
			add("Ctrl+S Review changes", "Actions", Action, true, func(m operatorModel) (bool, string) {
				if m.canStartConfigWorkspace() && len(m.stagedConfigOperations()) > 0 {
					return true, ""
				}
				return false, "No admitted staged configuration changes"
			}, nil, "ctrl+s")
		}
		if m.draft.Action == "config_patch" && m.draft.Preview == nil && !m.draft.Sent && !m.railFocused {
			extra("Ctrl+S Review changes", "ctrl+s")
		}
		if !m.railFocused {
			for _, binding := range m.editorControls() {
				extra("Editor "+binding.Label, binding.Keys...)
			}
		}

	}
	terminal := m.terminal != nil && m.terminal.inputEnabled && !m.helpOpen && m.palette == nil
	if (!scope.TextFocused || m.palette != nil) && !terminal && !m.discardQuitReview {
		if !m.helpOpen {
			add("? Help", "Global", Global, true, alwaysEnabled, func(m *operatorModel) tea.Cmd {
				m.helpOpen = true
				m.helpOffset = 0
				m.helpQuery = ""
				m.helpSearching = false
				return nil
			}, "?")
		}
		add(":/Ctrl+K Palette", "Global", Global, true, alwaysEnabled, func(m *operatorModel) tea.Cmd {
			if m.settingsOpen {
				m.settingsOpen = false
			}
			if m.helpOpen {
				m.helpOpen = false
				if m.palette == nil {
					m.openPalette()
				}
				return nil
			}
			if m.palette == nil {
				m.openPalette()
			} else {
				m.palette = nil
			}
			return nil
		}, ":", "ctrl+k")
		add("q Quit", "Global", Global, true, alwaysEnabled, func(m *operatorModel) tea.Cmd {
			if m.draft.Dirty && !m.draft.Sent && !m.draft.Retired || m.hasStagedConfig() {
				m.discardQuitReview = true
				return nil
			}
			m.stopLogFollow()
			m.invalidate()
			return tea.Quit
		}, "q")
	}
	quitLabel := "Ctrl+C"
	if m.taskTextFocused() || terminal {
		quitLabel = "Ctrl+C Quit"
	}
	add(quitLabel, "Global", Global, true, alwaysEnabled, func(m *operatorModel) tea.Cmd { m.stopLogFollow(); m.invalidate(); return tea.Quit }, "ctrl+c")
	// Fill owner callbacks after matching so aliases preserve their exact KeyMsg.
	var unique Bindings
	for _, binding := range result {
		if len(binding.Keys.Keys()) > 0 {
			unique = append(unique, binding)
		}
	}
	return unique
}
func (m operatorModel) dispatchKey(msg tea.KeyMsg) (tea.Model, tea.Cmd) {
	if m.approvalModal != nil {
		return m, m.approvalModalKey(msg)
	}
	if !msg.Paste && msg.String() == "ctrl+enter" {
		if !m.viewsRailFocusEligible() {
			return m, nil
		}
		return m, m.openRailSelectionFocusMain()
	}
	if m.helpOpen && m.helpSearching && msg.Type != tea.KeyCtrlC {
		return m.searchHelpKey(msg)
	}
	if m.handleListFilterKey(msg) {
		return m, nil
	}
	if m.terminal != nil && m.terminal.inputEnabled && !m.helpOpen && m.palette == nil {
		return m.runOwnedKey(msg)
	}
	if m.discardQuitReview {
		return m.runOwnedKey(msg)
	}
	var ignore bool
	msg, ignore = m.queueLiteralKey(msg)
	if ignore {
		return m, nil
	}
	if m.consumeQuotedPayloadKey(msg) {
		return m, nil
	}
	literal := m.navigationLiteralNext
	m.navigationLiteralNext = false
	if !m.helpOpen && msg.Type == tea.KeyCtrlV && (m.navigationTask() || m.palette != nil) {
		if m.palette == nil && m.quotedPayloadInputAllowed() {
			m.draft.LiteralNext = true
		} else {
			m.navigationLiteralNext = true
		}
		return m, nil
	}
	// Printable editor input and explicitly quoted keys precede host shortcuts.
	if literal && msg.Type != tea.KeyCtrlC {
		return m.runOwnedKey(msg)
	}
	if m.taskTextFocused() && !msg.Alt && (msg.Type == tea.KeyRunes || msg.Type == tea.KeySpace) {
		return m.runOwnedKey(msg)
	}
	// Palette keeps the established global host commands, while paste is literal.
	if m.palette != nil && (msg.Type == tea.KeyRunes || msg.Type == tea.KeySpace) && (msg.Paste || msg.Alt || len(msg.Runes) != 1 || !strings.Contains("q?:", string(msg.Runes))) {
		return m.runOwnedKey(msg)
	}
	if !m.helpOpen && m.palette == nil && m.deferNavigationKey(msg) {
		return m, nil
	}
	binding, ok := m.bindings().Match(m.keyScope(), msg)
	if !ok {
		if msg.String() == "n" && !m.helpOpen && m.palette == nil && m.navigationLevel() < 3 {
			m.stopLogFollow()
		}
		return m, nil
	}
	if enabled, _ := binding.Enabled(m); !enabled {
		return m, nil
	}
	if m.keysNotice && !m.helpOpen && msg.String() != "?" {
		m.acknowledgeKeysNotice()
	}
	if binding.Run == nil {
		binding.Run = ownedKey(msg)
	}
	cmd := binding.Run(&m)
	return m, cmd
}
