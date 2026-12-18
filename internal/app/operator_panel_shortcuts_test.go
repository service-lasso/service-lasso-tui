package app

import (
	"context"
	"fmt"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func panelShortcutState(m operatorModel) string {
	return fmt.Sprintf("journey=%s level=%d service=%s rail=%v l1=%d l2=%d expanded=%v row=%d scroll=%d detail=%d config=%d pane=%d logs=%v zoom=%v draft=%v/%v/%s action=%s cancel=%s",
		m.journey, m.navigationLevel(), m.service, m.railFocused, m.l1RailCursor, m.l2RailCursor, m.l1RailExpanded,
		m.row, m.scroll, m.detailTab, m.configTab, m.stackPane, m.stackLogsDock, m.stackZoom,
		m.draft.Dirty, m.draft.Sent, m.draft.Action, m.serviceShortcutAction, m.cancelReviewID)
}

func panelFocusViews(t *testing.T, m operatorModel) operatorModel {
	t.Helper()
	if m.railFocused {
		return m
	}
	for i := 0; i < 4; i++ {
		m = railFocusKey(t, m, "tab")
		if m.railFocused {
			return m
		}
	}
	t.Fatal("unable to focus the Views tree")
	return m
}

func TestPanelShortcutsL1MainArrowsAndBracketsAreNoops(t *testing.T) {
	cases := []struct{ name, journey string }{
		{"Services", "overview"},
		{"Graph", "graph"},
		{"Fleet", "fleet"},
		{"Inbox", "inbox"},
		{"Queue", "queue"},
		{"Audit", "audit"},
		{"Catalog", "catalog"},
		{"Admin Security", "security"},
		{"Admin MCP", "mcp"},
		{"Admin Network", "network"},
		{"Admin Installed", "installed"},
		{"Admin Routes", "routes"},
		{"Admin Telemetry", "telemetry"},
		{"Admin Secrets Broker", "secrets_broker"},
		{"Admin Register", "register"},
		{"Instances", "instances"},
	}
	keys := []struct {
		name string
		msg  tea.KeyMsg
	}{
		{"left", registryKey("left")},
		{"right", registryKey("right")},
		{"open-bracket", registryKey("[")},
		{"close-bracket", registryKey("]")},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			m := railFocusL1(t, tc.journey, 120, 36)
			if m.railFocused {
				t.Fatal("fixture unexpectedly started on the Views tree")
			}
			before := panelShortcutState(m)
			for _, key := range keys {
				next, _ := m.Update(key.msg)
				m = next.(operatorModel)
				if panelShortcutState(m) != before {
					t.Fatalf("%s changed Main-panel state\nbefore %s\nafter  %s", key.name, before, panelShortcutState(m))
				}
			}
			if m.journey != tc.journey || m.navigationLevel() != 1 || m.service != "" || m.railFocused {
				t.Fatalf("Main navigation escaped: journey=%s level=%d service=%q rail=%v", m.journey, m.navigationLevel(), m.service, m.railFocused)
			}
			for _, key := range []string{"left", "right", "[", "]"} {
				if m.bindingAllowed(key) {
					t.Fatalf("Main panel advertised Views-tree key %q", key)
				}
			}
		})
	}
}

func TestPanelShortcutsInboxMainArrowsStayInboxL1(t *testing.T) {
	m := railFocusL1(t, "inbox", 120, 36)
	cursor, expanded := m.l1RailCursor, m.l1RailExpanded
	for _, key := range []tea.KeyMsg{registryKey("left"), registryKey("right")} {
		next, _ := m.Update(key)
		m = next.(operatorModel)
		if m.journey != "inbox" || m.navigationLevel() != 1 || m.service != "" || m.railFocused {
			t.Fatalf("Activity Inbox Main %s escaped: journey=%s level=%d service=%q rail=%v", key.String(), m.journey, m.navigationLevel(), m.service, m.railFocused)
		}
		if m.l1RailCursor != cursor || fmt.Sprint(m.l1RailExpanded) != fmt.Sprint(expanded) {
			t.Fatalf("Activity Inbox Main %s mutated the unfocused Views tree: cursor=%d expanded=%v", key.String(), m.l1RailCursor, m.l1RailExpanded)
		}
	}
}

func TestPanelShortcutsL1ViewsFocusedOwnsTreeKeys(t *testing.T) {
	t.Run("left and right expand collapse and open", func(t *testing.T) {
		m := railFocusL1(t, "fleet", 120, 36)
		m = panelFocusViews(t, m)
		index := -1
		for i, entry := range m.l1RailEntries() {
			if !entry.IsSub && entry.RootIndex == 2 {
				index = i
				break
			}
		}
		if index < 0 {
			t.Fatal("Activity root missing")
		}
		m.l1RailCursor = index
		beforeEntries := len(m.l1RailEntries())
		m = railFocusKey(t, m, "right")
		if !m.railFocused || !m.l1RootExpanded(2) || len(m.l1RailEntries()) <= beforeEntries || m.journey != "fleet" {
			t.Fatal("right on collapsed Views root did not expand it")
		}
		m = railFocusKey(t, m, "left")
		if !m.railFocused || m.l1RootExpanded(2) {
			t.Fatal("left on expanded Views root did not collapse it")
		}
		m = railFocusKey(t, m, "right")
		m = railFocusKey(t, m, "right")
		if !m.railFocused || m.journey != "inbox" || m.navigationLevel() != 1 {
			t.Fatalf("right on expanded root did not open inbox while staying in Views: journey=%s level=%d rail=%v", m.journey, m.navigationLevel(), m.railFocused)
		}

		sub := railFocusL1(t, "security", 120, 36)
		sub = panelFocusViews(t, sub)
		subIndex, parentIndex := -1, -1
		for i, entry := range sub.l1RailEntries() {
			if entry.IsSub && entry.Journey == "security" {
				subIndex = i
			}
			if !entry.IsSub && entry.RootIndex == 4 {
				parentIndex = i
			}
		}
		if subIndex < 0 || parentIndex < 0 {
			t.Fatal("Admin Views fixture missing active subview")
		}
		sub.l1RailCursor = subIndex
		sub = railFocusKey(t, sub, "left")
		if !sub.railFocused || sub.l1RailCursor != parentIndex || sub.l1RootExpanded(4) == false {
			t.Fatalf("left on subview did not move to expanded parent: cursor=%d rail=%v", sub.l1RailCursor, sub.railFocused)
		}
	})

	t.Run("brackets switch subviews only on the Views tree", func(t *testing.T) {
		for _, tc := range []struct {
			name, start, next string
		}{
			{"Stack", "overview", "graph"},
			{"Activity", "inbox", "queue"},
			{"Admin", "security", "mcp"},
		} {
			t.Run(tc.name, func(t *testing.T) {
				m := railFocusL1(t, tc.start, 120, 36)
				mainBefore := panelShortcutState(m)
				next, _ := m.Update(registryKey("]"))
				m = next.(operatorModel)
				if panelShortcutState(m) != mainBefore {
					t.Fatal("] changed state while Main was focused")
				}
				m = panelFocusViews(t, m)
				if !m.bindingAllowed("]") || !m.bindingAllowed("[") {
					t.Fatal("Views tree did not bind subview brackets")
				}
				m = railFocusKey(t, m, "]")
				if m.journey != tc.next || m.navigationLevel() != 1 || !m.railFocused {
					t.Fatalf("Views ] did not switch to %s: journey=%s level=%d rail=%v", tc.next, m.journey, m.navigationLevel(), m.railFocused)
				}
				m = panelFocusViews(t, m)
				m = railFocusKey(t, m, "[")
				if m.journey != tc.start || m.navigationLevel() != 1 || !m.railFocused {
					t.Fatalf("Views [ did not switch back to %s: journey=%s level=%d rail=%v", tc.start, m.journey, m.navigationLevel(), m.railFocused)
				}
			})
		}
	})

	t.Run("Views focus keeps quick jumps and blocks Main actions", func(t *testing.T) {
		cases := []struct {
			journey string
			keys    []string
		}{
			{"overview", []string{"S", "X", "R", "L", "D", "C", "x", "*", "z", "e", "w", "f", "F", "m", "H", "P", "K", "Y", "y"}},
			{"fleet", []string{"A", "Z", "W", "O", "U", "S", "X", "R", "L", "D"}},
			{"inbox", []string{"m", "H", "S", "X", "R", "L", "D"}},
		}
		for _, tc := range cases {
			t.Run(tc.journey, func(t *testing.T) {
				m := railFocusL1(t, tc.journey, 120, 36)
				m = panelFocusViews(t, m)
				before := panelShortcutState(m)
				for _, key := range tc.keys {
					next, _ := m.Update(registryKey(key))
					m = next.(operatorModel)
					if !m.railFocused || panelShortcutState(m) != before {
						t.Fatalf("Main action key %q leaked into focused Views tree\nbefore %s\nafter  %s", key, before, panelShortcutState(m))
					}
				}
				m = railFocusKey(t, m, "4")
				if m.journey != "catalog" || m.navigationLevel() != 1 || !m.railFocused {
					t.Fatal("digit quick jump from Views tree left the Views panel")
				}
				m = railFocusKey(t, m, "2")
				if m.journey != "fleet" || m.navigationLevel() != 1 || !m.railFocused {
					t.Fatal("digit quick jump from Views tree failed")
				}
				m = railFocusKey(t, m, "tab")
				if m.railFocused {
					t.Fatal("Tab did not leave the Views panel")
				}
				m = railFocusKey(t, m, "1")
				if m.journey != "overview" || m.navigationLevel() != 1 || m.railFocused {
					t.Fatal("digit quick jump from Main failed or entered Views")
				}
			})
		}
	})
}

func TestPanelShortcutsStackPanesDoNotSwitchViews(t *testing.T) {
	panes := []struct {
		name string
		tab  int
		pane int
		logs bool
	}{
		{"Services", 0, 0, false},
		{"Inspector", 1, 1, false},
		{"Logs", 2, 2, true},
	}
	for _, tc := range panes {
		t.Run(tc.name, func(t *testing.T) {
			m := stackRunningFixture()
			m.ctx = context.Background()
			m.width, m.height = 120, 36
			for i := 0; i < tc.tab; i++ {
				m = railFocusKey(t, m, "tab")
			}
			if !m.stackWorkspaceAvailable() || m.railFocused || m.stackPane != tc.pane || m.stackLogsDock != tc.logs {
				t.Fatalf("fixture did not prepare Stack %s pane: available=%v rail=%v pane=%d logs=%v", tc.name, m.stackWorkspaceAvailable(), m.railFocused, m.stackPane, m.stackLogsDock)
			}
			before := panelShortcutState(m)
			for _, key := range []string{"left", "right", "[", "]"} {
				next, _ := m.Update(registryKey(key))
				m = next.(operatorModel)
				if panelShortcutState(m) != before {
					t.Fatalf("Stack %s pane key %q escaped Main: before %s after %s", tc.name, key, before, panelShortcutState(m))
				}
			}
		})
	}
}

func TestPanelShortcutsL2ViewsFocusedOwnsTreeAndBlocksActions(t *testing.T) {
	sectionIndex := func(m operatorModel, journey string) int {
		t.Helper()
		for i, entry := range m.l2RailEntries() {
			if entry.Kind == l2RailServiceSection && entry.Section.Journey == journey {
				return i
			}
		}
		return -1
	}
	t.Run("arrows navigate the tree", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = panelFocusViews(t, m)
		if !m.railFocused || m.navigationLevel() != 2 || m.service == "" {
			t.Fatal("fixture did not focus L2 Views tree")
		}
		overview := sectionIndex(m, "detail")
		actions := sectionIndex(m, "lifecycle")
		if overview < 0 || actions != overview+1 || m.l2RailCursor != overview {
			t.Fatalf("unexpected L2 Views cursors overview=%d actions=%d cursor=%d", overview, actions, m.l2RailCursor)
		}
		m = railFocusKey(t, m, "down")
		if m.l2RailCursor != actions || !m.railFocused || m.journey != "detail" {
			t.Fatal("down did not move L2 Views cursor without switching section")
		}
		m = railFocusKey(t, m, "right")
		if !m.railFocused || m.journey != "lifecycle" || m.navigationLevel() != 2 {
			t.Fatalf("right did not open Actions while staying in Views: journey=%s level=%d rail=%v", m.journey, m.navigationLevel(), m.railFocused)
		}
		m = panelFocusViews(t, m)
		m = railFocusKey(t, m, "left")
		header := -1
		for i, entry := range m.l2RailEntries() {
			if entry.Kind == l2RailServiceHeader {
				header = i
				break
			}
		}
		if !m.railFocused || header < 0 || m.l2RailCursor != header || m.journey != "lifecycle" {
			t.Fatalf("left on L2 Views section did not move to service header: cursor=%d header=%d rail=%v journey=%s", m.l2RailCursor, header, m.railFocused, m.journey)
		}
	})
	t.Run("section letters remain shortcuts", func(t *testing.T) {
		for _, section := range operatorServiceSections {
			m := railFocusL2(t, 120, 40)
			m = panelFocusViews(t, m)
			next := railFocusKey(t, m, section.Key)
			if next.navigationLevel() != 2 || next.service != m.service || next.journey != section.Journey || !next.railFocused {
				t.Fatalf("L2 Views section %q did not select %s in Views: journey=%s service=%q level=%d rail=%v", section.Key, section.Journey, next.journey, next.service, next.navigationLevel(), next.railFocused)
			}
			entries := next.l2RailEntries()
			if next.l2RailCursor < 0 || next.l2RailCursor >= len(entries) || entries[next.l2RailCursor].Kind != l2RailServiceSection || entries[next.l2RailCursor].Section.Key != section.Key || !entries[next.l2RailCursor].Active {
				t.Fatalf("L2 Views cursor %d did not track active section %q: %+v", next.l2RailCursor, section.Key, entries)
			}
		}
	})
	t.Run("Main action keys do not leak", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = panelFocusViews(t, m)
		before := panelShortcutState(m)
		for _, key := range []string{"S", "X", "R", "L", "D", "C", "x", "*", "z", "w", "f", "F", "y", "H", "P", "K", "Y"} {
			next, _ := m.Update(registryKey(key))
			m = next.(operatorModel)
			if !m.railFocused || panelShortcutState(m) != before {
				t.Fatalf("L2 Main action key %q leaked into focused Views tree\nbefore %s\nafter  %s", key, before, panelShortcutState(m))
			}
		}
	})
}

func TestPanelShortcutsL2MainArrowsAndBracketsAreNoops(t *testing.T) {
	for _, section := range operatorServiceSections {
		t.Run(section.Label, func(t *testing.T) {
			m := serviceDetailsModel(120, 40)
			m.ctx = context.Background()
			m.journey = section.Journey
			m.navigationSectionMode(section)
			m.acceptPageSelection(m.ticket())
			if m.navigationLevel() != 2 || m.service != "@nginx" || m.railFocused {
				t.Fatalf("fixture is not L2 Main service: level=%d service=%q rail=%v", m.navigationLevel(), m.service, m.railFocused)
			}
			before := panelShortcutState(m)
			for _, key := range []string{"left", "right", "[", "]"} {
				next, _ := m.Update(registryKey(key))
				m = next.(operatorModel)
				if panelShortcutState(m) != before {
					t.Fatalf("L2 Main %s key %q changed section/navigation\nbefore %s\nafter  %s", section.Label, key, before, panelShortcutState(m))
				}
			}
			for _, key := range []string{"left", "right", "[", "]"} {
				if m.bindingAllowed(key) {
					t.Fatalf("L2 Main %s advertised key %q", section.Label, key)
				}
			}
			m.loading = false
			m.acceptPageSelection(m.ticket())
			if !m.bindingAllowed(section.Key) {
				t.Fatalf("L2 Main %s lost section letter %q", section.Label, section.Key)
			}
		})
	}
}

func TestPanelShortcutsL2MainSectionLettersRemainShortcuts(t *testing.T) {
	for _, section := range operatorServiceSections {
		t.Run(section.Label, func(t *testing.T) {
			m := serviceDetailsModel(120, 40)
			m.ctx = context.Background()
			next := railFocusKey(t, m, section.Key)
			if next.navigationLevel() != 2 || next.service != m.service || next.journey != section.Journey || next.railFocused {
				t.Fatalf("Main section %q selected %s/%s L%d rail=%v", section.Key, next.journey, next.service, next.navigationLevel(), next.railFocused)
			}
		})
	}
}

func TestPanelShortcutsOverlaysKeepOwnLeftRight(t *testing.T) {
	t.Run("Help", func(t *testing.T) {
		m := railFocusL1(t, "inbox", 120, 36)
		before := panelShortcutState(m)
		next, _ := m.Update(registryKey("?"))
		m = next.(operatorModel)
		if !m.helpOpen {
			t.Fatal("? did not open Help")
		}
		for _, key := range []string{"left", "right", "[", "]"} {
			next, _ := m.Update(registryKey(key))
			m = next.(operatorModel)
			if !m.helpOpen || panelShortcutState(m) != before {
				t.Fatalf("Help key %q closed overlay or changed underlying navigation", key)
			}
		}
		next, _ = m.Update(registryKey("/"))
		m = next.(operatorModel)
		next, _ = m.Update(registryKey("abc"))
		m = next.(operatorModel)
		query := m.helpQuery
		for _, key := range []string{"left", "right"} {
			next, _ = m.Update(registryKey(key))
			m = next.(operatorModel)
			if !m.helpOpen || !m.helpSearching || m.helpQuery != query || panelShortcutState(m) != before {
				t.Fatalf("Help search key %q escaped into navigation", key)
			}
		}
		next, _ = m.Update(registryKey("esc"))
		m = next.(operatorModel)
		if m.helpSearching || m.helpQuery != "" || !m.helpOpen {
			t.Fatal("Help search Esc did not clear search only")
		}
		next, _ = m.Update(registryKey("esc"))
		m = next.(operatorModel)
		if m.helpOpen || panelShortcutState(m) != before {
			t.Fatal("Help Esc did not restore the underlying panel")
		}
	})

	t.Run("Settings", func(t *testing.T) {
		oldTheme := ActiveOperatorTheme()
		t.Cleanup(func() { _ = SetOperatorTheme(oldTheme) })
		if err := SetOperatorTheme("dark"); err != nil {
			t.Fatal(err)
		}
		m := railFocusL1(t, "inbox", 120, 36)
		m.railFocused = false
		m.settingsOpen = true
		m.settingsRow = 0
		m.preferences = operatorPreferences{Theme: "dark", Cadence: "normal"}
		before := panelShortcutState(m)
		next, _ := m.Update(registryKey("right"))
		m = next.(operatorModel)
		if !m.settingsOpen || m.preferences.Theme != "light" || panelShortcutState(m) != before {
			t.Fatal("Settings right did not keep its own theme control")
		}
		next, _ = m.Update(registryKey("left"))
		m = next.(operatorModel)
		if !m.settingsOpen || m.preferences.Theme != "dark" || panelShortcutState(m) != before {
			t.Fatal("Settings left did not keep its own theme control")
		}
		for _, key := range []string{"[", "]"} {
			next, _ = m.Update(registryKey(key))
			m = next.(operatorModel)
			if !m.settingsOpen || panelShortcutState(m) != before {
				t.Fatalf("Settings key %q escaped into navigation", key)
			}
		}
	})

	t.Run("Command Palette", func(t *testing.T) {
		m := railFocusL1(t, "inbox", 120, 36)
		before := panelShortcutState(m)
		next, _ := m.Update(registryKey(":"))
		m = next.(operatorModel)
		if m.palette == nil {
			t.Fatal(": did not open Command Palette")
		}
		for _, key := range []string{"left", "right"} {
			next, _ := m.Update(registryKey(key))
			m = next.(operatorModel)
			if m.palette == nil || m.palette.Query != "" || panelShortcutState(m) != before {
				t.Fatalf("Palette key %q escaped into navigation or query", key)
			}
		}
		for _, key := range []string{"[", "]"} {
			query := m.palette.Query
			next, _ := m.Update(registryKey(key))
			m = next.(operatorModel)
			if m.palette == nil || m.palette.Query != query+key || panelShortcutState(m) != before {
				t.Fatalf("Palette literal %q did not stay in palette input", key)
			}
		}
		next, _ = m.Update(registryKey("esc"))
		m = next.(operatorModel)
		if m.palette != nil || panelShortcutState(m) != before {
			t.Fatal("Palette Esc did not restore Main")
		}
	})
}

func TestPanelShortcutsHintsAndHelpReflectFocus(t *testing.T) {
	t.Run("L1 Main", func(t *testing.T) {
		for _, journey := range []string{"overview", "inbox", "security"} {
			m := railFocusL1(t, journey, 120, 36)
			footer := m.navigationFooter()
			help := strings.Join(m.operatorHelpLines(), "\n")
			for _, forbidden := range []string{"←/→", "Left/Right", "[/]"} {
				if strings.Contains(footer, forbidden) {
					t.Fatalf("L1 Main %s footer advertised %q: %q", journey, forbidden, footer)
				}
			}
			for _, forbidden := range []string{"←/→ / 1–6 views", "Left/Right and 1–6 remain view shortcuts", "left, right", "[, ] · [/] subviews"} {
				if strings.Contains(help, forbidden) {
					t.Fatalf("L1 Main %s help advertised %q", journey, forbidden)
				}
			}
			if !strings.Contains(help, "1–6 jump views") || !strings.Contains(help, "belong to the Views tree") {
				t.Fatalf("L1 Main %s help did not describe the new focus-scoped behaviour", journey)
			}
			if !m.bindingAllowed("1") || !m.bindingAllowed("6") {
				t.Fatal("L1 Main lost 1–6 quick view jumps")
			}
			for _, key := range []string{"left", "right", "[", "]"} {
				if m.bindingAllowed(key) {
					t.Fatalf("L1 Main %s help/footer advertised key %q", journey, key)
				}
			}
		}
	})

	t.Run("L2 Main service", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		footer := m.navigationFooter()
		help := strings.Join(m.operatorHelpLines(), "\n")
		for _, forbidden := range []string{"←/→", "Left/Right", "[/]"} {
			if strings.Contains(footer, forbidden) {
				t.Fatalf("L2 Main footer advertised %q: %q", forbidden, footer)
			}
		}
		for _, forbidden := range []string{"←/→/letters sections", "Main panel: Left/Right and section letters stay inside this service item."} {
			if strings.Contains(help, forbidden) {
				t.Fatalf("L2 Main help advertised %q", forbidden)
			}
		}
		if !strings.Contains(help, "section letters switch sections") || !strings.Contains(help, "belong to the Views tree") {
			t.Fatal("L2 Main help did not describe the new focus-scoped behaviour")
		}
		if m.bindingAllowed("left") || m.bindingAllowed("right") || m.bindingAllowed("[") || m.bindingAllowed("]") {
			t.Fatal("L2 Main advertised Views-tree arrow/bracket keys")
		}
		for _, section := range operatorServiceSections {
			if !m.bindingAllowed(section.Key) {
				t.Fatalf("L2 Main lost section letter %q", section.Key)
			}
		}
	})

	t.Run("L1 Views focused", func(t *testing.T) {
		m := railFocusL1(t, "overview", 120, 36)
		m = panelFocusViews(t, m)
		help := strings.Join(m.operatorHelpLines(), "\n")
		for _, key := range []string{"left", "right", "[", "]"} {
			if !m.bindingAllowed(key) {
				t.Fatalf("L1 Views focused lost key %q", key)
			}
		}
		if strings.Contains(m.navigationFooter(), "1–6 views") {
			t.Fatalf("L1 Views footer advertised a non-footer view key: %q", m.navigationFooter())
		}
		if !strings.Contains(help, "→ expand/open") || !strings.Contains(help, "← collapse") || !strings.Contains(help, "[/] switches Services / Graph.") {
			t.Fatal("L1 Views help did not describe its own tree keys")
		}
	})

	t.Run("L2 Views focused", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = panelFocusViews(t, m)
		help := strings.Join(m.operatorHelpLines(), "\n")
		for _, key := range []string{"left", "right"} {
			if !m.bindingAllowed(key) {
				t.Fatalf("L2 Views focused lost key %q", key)
			}
		}
		for _, section := range operatorServiceSections {
			if !m.bindingAllowed(section.Key) {
				t.Fatalf("L2 Views focused lost section key %q", section.Key)
			}
		}
		if !strings.Contains(help, "→ expand/open") {
			t.Fatal("L2 Views help did not describe tree navigation")
		}
	})
}

func TestPanelShortcutsGlobalKeysStayGlobalInBothPanels(t *testing.T) {
	for _, pane := range []struct {
		name string
		rail bool
	}{
		{"Main", false},
		{"Views", true},
	} {
		t.Run(pane.name, func(t *testing.T) {
			m := railFocusL1(t, "inbox", 120, 36)
			if pane.rail {
				m = railFocusKey(t, m, "tab")
			}
			if m.railFocused != pane.rail {
				t.Fatalf("fixture focus mismatch: rail=%v", m.railFocused)
			}
			for _, key := range []string{"?", ":", "ctrl+k", "q", "ctrl+c", "tab", "shift+tab"} {
				if !m.bindingAllowed(key) {
					t.Fatalf("%s lost global key %q", pane.name, key)
				}
			}
			next, _ := m.Update(registryKey("?"))
			m = next.(operatorModel)
			if !m.helpOpen {
				t.Fatal("? did not open Help")
			}
			next, _ = m.Update(registryKey("esc"))
			m = next.(operatorModel)
			if m.helpOpen {
				t.Fatal("Esc did not close Help")
			}
			next, _ = m.Update(registryKey("tab"))
			m = next.(operatorModel)
			if m.railFocused == pane.rail || m.navigationLevel() != 1 {
				t.Fatalf("Tab did not move focus from %s", pane.name)
			}
			if pane.rail {
				next, _ = m.Update(registryKey("shift+tab"))
				m = next.(operatorModel)
				if !m.railFocused {
					t.Fatal("Shift+Tab did not restore Views focus")
				}
				next, _ = m.Update(registryKey("esc"))
				m = next.(operatorModel)
				if m.railFocused || m.journey != "inbox" || m.navigationLevel() != 1 {
					t.Fatal("Esc on Views did not return to Main at L1")
				}
			} else {
				if !m.railFocused {
					t.Fatal("Tab did not move focus from Main to Views")
				}
				next, _ = m.Update(registryKey("shift+tab"))
				m = next.(operatorModel)
				if m.railFocused {
					t.Fatal("Shift+Tab did not move focus from Views to Main")
				}
			}
		})
	}
}

func TestPanelShortcutsMainOwnedInputsKeepLeftRight(t *testing.T) {
	t.Run("list filter", func(t *testing.T) {
		m := railFocusL1(t, "inbox", 120, 36)
		m.inbox.Rows = []api.OperatorInboxRow{{RowID: "a", Summary: "alpha"}, {RowID: "b", Summary: "bravo"}}
		m.acceptPageSelection(m.ticket())
		m.beginListFilter()
		next, _ := m.Update(registryKey("l"))
		m = next.(operatorModel)
		query := m.listFilter.Query
		row, scroll := m.row, m.scroll
		for _, key := range []string{"left", "right"} {
			next, _ := m.Update(registryKey(key))
			m = next.(operatorModel)
			if m.listFilter == nil || !m.listFilter.Focused || m.listFilter.Query != query || m.row != row || m.scroll != scroll || m.journey != "inbox" {
				t.Fatalf("focused filter key %q escaped or mutated filter", key)
			}
		}
	})
}
