package app

import (
	"context"
	"fmt"
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func railFocusKey(t *testing.T, m operatorModel, key string) operatorModel {
	t.Helper()
	next, _ := m.Update(registryKey(key))
	return next.(operatorModel)
}

func railFocusL1(t *testing.T, journey string, width, height int) operatorModel {
	t.Helper()
	m := sharedScreenFixture(journey, "success", width, height)
	m.ctx = context.Background()
	if m.navigationLevel() != 1 {
		t.Fatalf("fixture %s is L%d, want L1", journey, m.navigationLevel())
	}
	return m
}

func railFocusL2(t *testing.T, width, height int) operatorModel {
	t.Helper()
	m := serviceDetailsModel(width, height)
	m.ctx = context.Background()
	return m
}

func TestRailFocusStackTabCycleIncludesLogsAndReverse(t *testing.T) {
	m := stackRunningFixture()
	m.ctx = context.Background()
	m.width, m.height = 120, 36
	if !m.stackWorkspaceAvailable() {
		t.Fatal("stack fixture cannot exercise the workspace pane cycle")
	}
	if m.stackPane != 0 || m.railFocused {
		t.Fatal("stack fixture did not start on services/main")
	}
	m = railFocusKey(t, m, "tab")
	if m.stackPane != 1 || m.railFocused {
		t.Fatal("first Tab did not move services -> inspector")
	}
	m = railFocusKey(t, m, "tab")
	if m.stackPane != 2 || !m.stackLogsDock || m.railFocused {
		t.Fatal("second Tab did not move inspector -> logs dock")
	}
	if !strings.Contains(ansi.Strip(m.View()), "Logs · ") {
		t.Fatal("logs pane did not reveal the selected service dock")
	}
	m = railFocusKey(t, m, "tab")
	if !m.railFocused {
		t.Fatal("third Tab did not move logs -> Views rail")
	}
	m = railFocusKey(t, m, "tab")
	if m.railFocused || m.stackPane != 0 || m.stackLogsDock {
		t.Fatal("fourth Tab did not return Views rail -> services")
	}
	m = railFocusKey(t, m, "shift+tab")
	if !m.railFocused {
		t.Fatal("Shift+Tab from services did not enter the Views rail")
	}
	m = railFocusKey(t, m, "tab")
	if m.railFocused || m.stackPane != 0 {
		t.Fatal("Tab from rail did not restore services pane")
	}
}

func TestRailFocusTabCycleOnOtherL1Screens(t *testing.T) {
	for _, journey := range []string{"security", "fleet", "inbox", "catalog", "instances"} {
		t.Run(journey, func(t *testing.T) {
			m := railFocusL1(t, journey, 120, 36)
			if m.railFocused {
				t.Fatal("fixture unexpectedly started on the rail")
			}
			m = railFocusKey(t, m, "tab")
			if !m.railFocused || m.navigationLevel() != 1 {
				t.Fatal("Tab did not focus the Views rail")
			}
			m = railFocusKey(t, m, "tab")
			if m.railFocused || m.navigationLevel() != 1 {
				t.Fatal("Tab did not return focus to the main panel")
			}
			m = railFocusKey(t, m, "shift+tab")
			if !m.railFocused || m.navigationLevel() != 1 {
				t.Fatal("Shift+Tab did not focus the Views rail")
			}
			m = railFocusKey(t, m, "shift+tab")
			if m.railFocused || m.navigationLevel() != 1 {
				t.Fatal("Shift+Tab did not return focus to the main panel")
			}
		})
	}
}

func TestRailFocusL1TreeNavigation(t *testing.T) {
	t.Run("cursor movement", func(t *testing.T) {
		m := railFocusL1(t, "fleet", 120, 36)
		m = railFocusKey(t, m, "tab")
		if !m.railFocused {
			t.Fatal("rail not focused")
		}
		start := m.l1RailCursor
		m = railFocusKey(t, m, "up")
		if m.l1RailCursor != max(0, start-1) {
			t.Fatalf("up moved cursor to %d from %d", m.l1RailCursor, start)
		}
		m = railFocusKey(t, m, "down")
		if m.l1RailCursor != start {
			t.Fatalf("down restored cursor to %d, want %d", m.l1RailCursor, start)
		}
		m = railFocusKey(t, m, "j")
		if m.l1RailCursor != start+1 {
			t.Fatalf("j moved cursor to %d, want %d", m.l1RailCursor, start+1)
		}
		m = railFocusKey(t, m, "k")
		if m.l1RailCursor != start {
			t.Fatalf("k moved cursor to %d, want %d", m.l1RailCursor, start)
		}
	})

	t.Run("expand non-active roots and open parent", func(t *testing.T) {
		for _, tc := range []struct {
			name    string
			root    int
			rootPos int
			journey string
		}{
			{"Activity", 2, 2, "inbox"},
			{"Admin", 4, 4, "security"},
		} {
			t.Run(tc.name, func(t *testing.T) {
				m := railFocusL1(t, "fleet", 120, 36)
				m = railFocusKey(t, m, "tab")
				m.l1RailCursor = -1
				entries := m.l1RailEntries()
				index := -1
				for i, entry := range entries {
					if !entry.IsSub && entry.RootIndex == tc.root {
						index = i
						break
					}
				}
				if index < 0 {
					t.Fatal("root entry missing")
				}
				m.l1RailCursor = index
				before := len(m.l1RailEntries())
				m = railFocusKey(t, m, "right")
				if !m.railFocused || !m.l1RootExpanded(tc.root) {
					t.Fatal("right did not expand the collapsed non-active root")
				}
				if len(m.l1RailEntries()) <= before {
					t.Fatal("expanded root did not expose its subviews")
				}
				m = railFocusKey(t, m, "right")
				if m.railFocused || m.journey != tc.journey || m.navigationLevel() != 1 {
					t.Fatalf("right on expanded root did not open %s on main", tc.journey)
				}
			})
		}
	})

	t.Run("open leaf and subview", func(t *testing.T) {
		m := railFocusL1(t, "fleet", 120, 36)
		m = railFocusKey(t, m, "tab")
		entries := m.l1RailEntries()
		leaf := -1
		for i, entry := range entries {
			if !entry.IsSub && entry.RootIndex == 1 {
				leaf = i
				break
			}
		}
		if leaf < 0 {
			t.Fatal("Fleet leaf missing")
		}
		m.l1RailCursor = leaf
		m = railFocusKey(t, m, "right")
		if m.railFocused || m.journey != "fleet" || m.navigationLevel() != 1 {
			t.Fatal("right on leaf did not open Fleet and move focus to main")
		}

		sub := railFocusL1(t, "security", 120, 36)
		sub = railFocusKey(t, sub, "tab")
		subEntries := sub.l1RailEntries()
		subIndex := -1
		for i, entry := range subEntries {
			if entry.IsSub && entry.Journey == "mcp" {
				subIndex = i
				break
			}
		}
		if subIndex < 0 {
			t.Fatal("Admin subview missing")
		}
		sub.l1RailCursor = subIndex
		sub = railFocusKey(t, sub, "right")
		if sub.railFocused || sub.journey != "mcp" || sub.navigationLevel() != 1 {
			t.Fatal("right on subview did not open it and move focus to main")
		}
	})

	t.Run("left navigation and collapse", func(t *testing.T) {
		m := railFocusL1(t, "security", 120, 36)
		m = railFocusKey(t, m, "tab")
		entries := m.l1RailEntries()
		subIndex, parentIndex := -1, -1
		for i, entry := range entries {
			if entry.IsSub && entry.Journey == "security" {
				subIndex = i
			}
			if !entry.IsSub && entry.RootIndex == 4 {
				parentIndex = i
			}
		}
		if subIndex < 0 || parentIndex < 0 {
			t.Fatal("Admin tree fixture missing root or active subview")
		}
		m.l1RailCursor = subIndex
		m = railFocusKey(t, m, "left")
		if m.l1RailCursor != parentIndex || !m.railFocused {
			t.Fatalf("left from subview moved cursor to %d, want parent %d", m.l1RailCursor, parentIndex)
		}
		m = railFocusKey(t, m, "left")
		if m.l1RootExpanded(4) {
			t.Fatal("left on expanded parent did not collapse it")
		}
		for _, entry := range m.l1RailEntries() {
			if entry.IsSub && entry.RootIndex == 4 {
				t.Fatal("collapsed parent still exposed subviews")
			}
		}
	})

	t.Run("enter opens and esc returns to main", func(t *testing.T) {
		m := railFocusL1(t, "fleet", 120, 36)
		m = railFocusKey(t, m, "tab")
		entries := m.l1RailEntries()
		for i, entry := range entries {
			if !entry.IsSub && entry.RootIndex == 3 {
				m.l1RailCursor = i
				break
			}
		}
		m = railFocusKey(t, m, "enter")
		if m.railFocused || m.journey != "catalog" || m.navigationLevel() != 1 {
			t.Fatal("Enter on rail entry did not open it and move focus to main")
		}

		back := railFocusL1(t, "security", 120, 36)
		back = railFocusKey(t, back, "tab")
		if !back.railFocused {
			t.Fatal("rail not focused")
		}
		back = railFocusKey(t, back, "esc")
		if back.railFocused || back.journey != "security" || back.navigationLevel() != 1 {
			t.Fatal("Esc did not return focus to main at L1")
		}
	})

	t.Run("quick jumps from rail and main", func(t *testing.T) {
		m := railFocusL1(t, "fleet", 120, 36)
		m = railFocusKey(t, m, "tab")
		m = railFocusKey(t, m, "4")
		if m.journey != "catalog" || m.railFocused || m.navigationLevel() != 1 {
			t.Fatal("digit quick jump from rail failed")
		}
		m = railFocusKey(t, m, "2")
		if m.journey != "fleet" || m.railFocused || m.navigationLevel() != 1 {
			t.Fatal("digit quick jump from main failed")
		}
	})

	t.Run("main panel action shortcuts suppressed", func(t *testing.T) {
		stack := stackRunningFixture()
		stack.ctx = context.Background()
		stack.width, stack.height = 120, 36
		stack = railFocusKey(t, stack, "shift+tab")
		if !stack.stackWorkspaceAvailable() || !stack.railFocused {
			t.Fatal("stack rail fixture invalid")
		}
		for _, key := range []string{"S", "X", "R", "L", "D", "z", "*"} {
			next := railFocusKey(t, stack, key)
			if next.journey != "overview" || next.serviceShortcutAction != "" || next.draft.Dirty || next.navigationLevel() != 1 || next.stackZoom {
				t.Fatalf("stack action shortcut %q fired while Views rail was focused", key)
			}
		}

		fleet := railFocusL1(t, "fleet", 120, 36)
		fleet = railFocusKey(t, fleet, "tab")
		for _, key := range []string{"A", "Z", "W", "O", "U"} {
			next := railFocusKey(t, fleet, key)
			if next.fleetShortcutAction != "" || next.draft.Dirty || next.navigationLevel() != 1 || next.journey != "fleet" {
				t.Fatalf("fleet action shortcut %q fired while Views rail was focused", key)
			}
		}

		activity := railFocusL1(t, "inbox", 120, 36)
		activity = railFocusKey(t, activity, "tab")
		for _, key := range []string{"m", "H"} {
			next := railFocusKey(t, activity, key)
			if next.activityShortcutAction != "" || next.draft.Dirty || next.navigationLevel() != 1 || next.journey != "inbox" {
				t.Fatalf("activity action shortcut %q fired while Views rail was focused", key)
			}
		}
	})
}

func TestRailFocusL2SectionRailNavigation(t *testing.T) {
	sectionIndex := func(m operatorModel, journey string) int {
		t.Helper()
		for i, entry := range m.l2RailEntries() {
			if entry.Kind == l2RailServiceSection && entry.Section.Journey == journey {
				return i
			}
		}
		return -1
	}
	t.Run("tab toggles between main and section rail", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		if m.railFocused {
			t.Fatal("service fixture started on rail")
		}
		m = railFocusKey(t, m, "tab")
		overview := sectionIndex(m, "detail")
		if !m.railFocused || overview < 0 || m.l2RailCursor != overview {
			t.Fatalf("Tab did not focus Views tree at Overview: focused=%v cursor=%d want=%d", m.railFocused, m.l2RailCursor, overview)
		}
		m = railFocusKey(t, m, "shift+tab")
		if m.railFocused {
			t.Fatal("Shift+Tab did not return to main panel")
		}
		m = railFocusKey(t, m, "tab")
		if !m.railFocused {
			t.Fatal("Tab did not restore Views tree focus")
		}
	})

	t.Run("up down and enter right open sections", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = railFocusKey(t, m, "tab")
		overview := sectionIndex(m, "detail")
		actions := sectionIndex(m, "lifecycle")
		if overview < 0 || actions != overview+1 {
			t.Fatalf("unexpected section positions overview=%d actions=%d", overview, actions)
		}
		m = railFocusKey(t, m, "down")
		if m.l2RailCursor != overview+1 {
			t.Fatalf("down moved cursor to %d, want %d", m.l2RailCursor, overview+1)
		}
		m = railFocusKey(t, m, "up")
		if m.l2RailCursor != overview {
			t.Fatalf("up moved cursor to %d, want %d", m.l2RailCursor, overview)
		}

		m = railFocusKey(t, m, "down")
		m = railFocusKey(t, m, "enter")
		if m.railFocused || m.journey != "lifecycle" || m.navigationLevel() != 2 || m.service != "@nginx" {
			t.Fatal("Enter on Views tree section did not open Actions on main")
		}

		right := railFocusL2(t, 120, 40)
		right = railFocusKey(t, right, "tab")
		right = railFocusKey(t, right, "end")
		if entries := right.l2RailEntries(); right.l2RailCursor != len(entries)-1 {
			t.Fatalf("end moved cursor to %d, want %d", right.l2RailCursor, len(entries)-1)
		}
		secrets := sectionIndex(right, "service_secrets")
		if secrets < 0 {
			t.Fatal("Secrets section missing from Views tree")
		}
		right.l2RailCursor = secrets
		right = railFocusKey(t, right, "right")
		if right.railFocused || right.journey != "service_secrets" || right.navigationLevel() != 2 {
			t.Fatal("right on Views tree section did not open Secrets on main")
		}
	})

	t.Run("section letter shortcuts still work from rail", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = railFocusKey(t, m, "tab")
		m = railFocusKey(t, m, "l")
		if m.railFocused || m.journey != "logs" || m.navigationLevel() != 2 {
			t.Fatal("section letter shortcut did not open Logs")
		}
		c := railFocusL2(t, 120, 40)
		c = railFocusKey(t, c, "tab")
		c = railFocusKey(t, c, "c")
		if c.railFocused || c.journey != "config" || c.navigationLevel() != 2 {
			t.Fatal("section letter shortcut did not open Config")
		}
	})

	t.Run("esc returns to L1 and restores position", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m.navigationParent = &operatorNavigationFrame{Journey: "overview", Row: 3, Scroll: 2}
		m.row, m.scroll = 5, 4
		m = railFocusKey(t, m, "tab")
		m = railFocusKey(t, m, "esc")
		if m.railFocused || m.navigationLevel() != 1 || m.journey != "overview" || m.service != "" || m.row != 3 || m.scroll != 2 {
			t.Fatalf("Section rail Esc did not restore L1 position: level=%d journey=%s service=%q row=%d scroll=%d", m.navigationLevel(), m.journey, m.service, m.row, m.scroll)
		}
	})

	t.Run("main panel action shortcuts suppressed", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		m = railFocusKey(t, m, "tab")
		for _, key := range []string{"S", "X", "R", "L", "D"} {
			next := railFocusKey(t, m, key)
			if next.journey != "detail" || next.serviceShortcutAction != "" || next.draft.Dirty || next.navigationLevel() != 2 || !next.railFocused {
				t.Fatalf("service action shortcut %q fired while Section rail was focused", key)
			}
		}
	})
}

func TestRailFocusFootersAndVisualIndicators(t *testing.T) {
	const accent = "38;2;84;223;208"
	t.Run("L1", func(t *testing.T) {
		withForcedColor(t, true)
		t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })
		t.Setenv("NO_COLOR", "")
		if err := SetOperatorTheme("dark"); err != nil {
			t.Fatal(err)
		}
		m := railFocusL1(t, "security", 120, 36)
		mainPlain := ansi.Strip(m.View())
		mainRaw := m.View()
		mainLines := strings.Split(mainPlain, "\n")
		if len(mainLines) != m.height {
			t.Fatalf("L1 main height %d/%d", len(mainLines), m.height)
		}
		mainFooter := mainLines[len(mainLines)-1]
		if !strings.Contains(mainFooter, "? help") || !strings.Contains(mainFooter, "Tab panels") || strings.Contains(mainFooter, "↑/↓ tree") {
			t.Fatalf("L1 main footer not contextual: %q", mainFooter)
		}

		rail := m
		rail = railFocusKey(t, rail, "tab")
		railPlain := ansi.Strip(rail.View())
		railRaw := rail.View()
		railLines := strings.Split(railPlain, "\n")
		if len(railLines) != rail.height {
			t.Fatalf("L1 rail height %d/%d", len(railLines), rail.height)
		}
		railFooter := railLines[len(railLines)-1]
		if !strings.Contains(railFooter, "↑/↓ tree") || !strings.Contains(railFooter, "Enter open") || !strings.Contains(railFooter, "← collapse") {
			t.Fatalf("L1 rail footer not contextual: %q", railFooter)
		}
		if mainRaw == railRaw || mainFooter == railFooter {
			t.Fatal("L1 focus change did not alter styling or footer")
		}
		railTop := strings.Split(railRaw, "\n")[1]
		mainTop := strings.Split(mainRaw, "\n")[1]
		if idx := strings.Index(railTop, "Views"); idx < 0 || !strings.Contains(railTop[:idx], accent) {
			t.Fatalf("L1 rail-focused frame did not accent the Views side: %q", railTop)
		}
		if idx := strings.Index(mainTop, "Views"); idx < 0 || strings.Contains(mainTop[:idx], accent) || !strings.Contains(mainTop[idx:], accent) {
			t.Fatalf("L1 main-focused frame did not accent the main side: %q", mainTop)
		}
	})

	t.Run("L2", func(t *testing.T) {
		withForcedColor(t, true)
		t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })
		t.Setenv("NO_COLOR", "")
		if err := SetOperatorTheme("dark"); err != nil {
			t.Fatal(err)
		}
		m := railFocusL2(t, 120, 40)
		mainRaw := m.View()
		mainPlain := ansi.Strip(mainRaw)
		mainLines := strings.Split(mainPlain, "\n")
		if len(mainLines) != m.height {
			t.Fatalf("L2 main height %d/%d", len(mainLines), m.height)
		}
		mainFooter := mainLines[len(mainLines)-1]
		if strings.Contains(mainFooter, "↑/↓ sections") || !strings.Contains(mainFooter, "? help") {
			t.Fatalf("L2 main footer not contextual: %q", mainFooter)
		}

		rail := railFocusKey(t, m, "tab")
		railRaw := rail.View()
		railPlain := ansi.Strip(railRaw)
		railLines := strings.Split(railPlain, "\n")
		if len(railLines) != rail.height {
			t.Fatalf("L2 rail height %d/%d", len(railLines), rail.height)
		}
		railFooter := railLines[len(railLines)-1]
		for _, want := range []string{"↑/↓ tree", "→ expand/open", "← collapse", "Enter open", "Tab panels", "Esc back", "? help"} {
			if !strings.Contains(railFooter, want) {
				t.Fatalf("L2 rail footer omitted %q: %q", want, railFooter)
			}
		}
		if mainRaw == railRaw || mainFooter == railFooter {
			t.Fatal("L2 focus change did not alter styling or footer")
		}
		railTop := strings.Split(railRaw, "\n")[1]
		mainTop := strings.Split(mainRaw, "\n")[1]
		if idx := strings.Index(railTop, "Views"); idx < 0 || !strings.Contains(railTop[:idx], accent) {
			t.Fatalf("L2 rail-focused frame did not accent the Views side: %q", railTop)
		}
		if idx := strings.Index(mainTop, "Views"); idx < 0 || strings.Contains(mainTop[:idx], accent) || !strings.Contains(mainTop[idx:], accent) {
			t.Fatalf("L2 main-focused frame did not accent the main side: %q", mainTop)
		}
	})
}

func TestRailFocusPersistentLeftRailAcrossScreens(t *testing.T) {
	assertFrame := func(t *testing.T, label string, m operatorModel, width, height int, heading string) {
		t.Helper()
		view := ansi.Strip(m.View())
		lines := strings.Split(view, "\n")
		if len(lines) != height {
			t.Fatalf("%s height %d, want %d\n%s", label, len(lines), height, view)
		}
		for _, line := range lines {
			if ansi.StringWidth(line) > width {
				t.Fatalf("%s width overflow %d>%d: %q", label, ansi.StringWidth(line), width, line)
			}
		}
		if !strings.Contains(view, "╭─ "+heading) || !strings.Contains(view, "╰─") {
			t.Fatalf("%s lost persistent %s rail\n%s", label, heading, view)
		}
	}
	for _, size := range [][2]int{{80, 24}, {120, 40}} {
		width, height := size[0], size[1]
		t.Run("list-filter", func(t *testing.T) {
			m := railFocusL1(t, "inbox", width, height)
			m.beginListFilter()
			assertFrame(t, "L1 list filter", m, width, height, "Views")
			if !strings.Contains(ansi.Strip(m.View()), "3 Activity") {
				t.Fatal("L1 list filter lost active root rail entry")
			}
		})
		t.Run("l1-action-modal", func(t *testing.T) {
			m := railFocusL1(t, "fleet", width, height)
			m.navigationTaskOpen = true
			m.fleetShortcutAction = api.OperatorStopAll
			m.draft = operatorDraft{Dirty: true, Scope: api.OperatorRuntimeScope, Action: api.OperatorStopAll}
			if !m.usesActionModal() {
				t.Fatal("fixture did not open L1 action modal")
			}
			assertFrame(t, "L1 action modal", m, width, height, "Views")
			if !strings.Contains(ansi.Strip(m.View()), "Stop all") {
				t.Fatal("L1 action modal lost its title")
			}
		})
		t.Run("l2-action-modal", func(t *testing.T) {
			m := railFocusL2(t, width, height)
			m.journey = "lifecycle"
			m.navigationTaskOpen = true
			m.serviceShortcutAction = "service_start"
			m.draft = operatorDraft{Dirty: true, Action: "service_start", Service: m.service}
			if !m.usesActionModal() {
				t.Fatal("fixture did not open L2 action modal")
			}
			assertFrame(t, "L2 action modal", m, width, height, "Views")
			if !strings.Contains(ansi.Strip(m.View()), "Start service") {
				t.Fatal("L2 action modal lost its title")
			}
		})
		t.Run("stack-notices-and-operation", func(t *testing.T) {
			m := stackRunningFixture()
			m.ctx = context.Background()
			m.width, m.height = width, height
			if !m.stackScreenEligible() {
				t.Fatal("stack fixture fell out of the shared frame")
			}
			m.warning = "Retained warning"
			m.operation = &api.OperatorReadback{Operation: api.OperatorOperation{OperationID: "mcp-operation-1234", ActionID: api.OperatorStopAll, Status: "succeeded", Phase: "completed", Targets: []string{"demo-api"}}}
			view := ansi.Strip(m.View())
			assertFrame(t, "Stack notices", m, width, height, "Views")
			for _, want := range []string{"Retained warning", "mcp-operation-1234", "runtime_stop_all succeeded/completed"} {
				if !strings.Contains(view, want) {
					t.Fatalf("Stack notices lost %q\n%s", want, view)
				}
			}
		})
		t.Run("inspection", func(t *testing.T) {
			m := railFocusL1(t, "fleet", width, height)
			m.navigationInspection = "Current field schema is unavailable. Refresh to retry."
			assertFrame(t, "inspection", m, width, height, "Views")
			if !strings.Contains(ansi.Strip(m.View()), "Current field schema is unavailable") {
				t.Fatal("inspection lost its body")
			}
			service := railFocusL2(t, width, height)
			service.navigationInspection = "Current field schema is unavailable. Refresh to retry."
			assertFrame(t, "service inspection", service, width, height, "Views")
			if !strings.Contains(ansi.Strip(service.View()), "Current field schema is unavailable") {
				t.Fatal("service inspection lost its body")
			}
		})
		t.Run("pinned-release", func(t *testing.T) {
			m := railFocusL1(t, "fleet", width, height)
			m.pinnedRelease = &operatorPinnedRelease{Ticket: m.ticket(), CurrentTag: "old", CandidateTag: "new"}
			assertFrame(t, "pinned release", m, width, height, "Views")
			if !strings.Contains(ansi.Strip(m.View()), "New releases") {
				t.Fatal("pinned release lost its body")
			}
			service := railFocusL2(t, width, height)
			service.journey = "lifecycle"
			service.service = "@tui"
			service.pinnedRelease = &operatorPinnedRelease{Ticket: service.ticket(), CurrentTag: "old", CandidateTag: "new"}
			assertFrame(t, "service pinned release", service, width, height, "Views")
			if !strings.Contains(ansi.Strip(service.View()), "New releases") {
				t.Fatal("service pinned release lost its body")
			}
		})
		t.Run("l1-l3-task", func(t *testing.T) {
			m := railFocusL1(t, "fleet", width, height)
			m.navigationTaskOpen = true
			m.navigationParent = &operatorNavigationFrame{Journey: "fleet", Row: 1}
			if m.navigationLevel() != 3 {
				t.Fatal("fixture did not enter L1 L3 task")
			}
			assertFrame(t, "L1 L3 task", m, width, height, "Views")
		})
	}
}

type railFocusCell struct {
	r  rune
	fg string
}

func railFocusCells(line string) []railFocusCell {
	var cells []railFocusCell
	fg := ""
	for i := 0; i < len(line); {
		if line[i] == '\x1b' && i+1 < len(line) && line[i+1] == '[' {
			j := i + 2
			for j < len(line) && line[j] != 'm' {
				j++
			}
			if j < len(line) {
				seq := line[i+2 : j]
				if seq == "" || seq == "0" {
					fg = ""
				} else {
					parts := strings.Split(seq, ";")
					for k := 0; k < len(parts); k++ {
						if parts[k] == "0" {
							fg = ""
						}
						if parts[k] == "38" && k+4 < len(parts) && parts[k+1] == "2" {
							fg = "38;2;" + parts[k+2] + ";" + parts[k+3] + ";" + parts[k+4]
							k += 4
						}
					}
				}
				i = j + 1
				continue
			}
		}
		r, size := utf8.DecodeRuneInString(line[i:])
		cells = append(cells, railFocusCell{r: r, fg: fg})
		i += size
	}
	return cells
}

func assertRailFocusBorder(t *testing.T, lines []string, focusedLeft bool) {
	t.Helper()
	const accent = "38;2;84;223;208"
	width := len(railFocusCells(lines[1]))
	dividerCol := 1 + l1RailWidthFor(width)
	check := func(rows []int, col int, wantAccent bool, side string) {
		t.Helper()
		for _, row := range rows {
			cells := railFocusCells(lines[row])
			if col < 0 || col >= len(cells) {
				t.Fatalf("%s row %d col %d out of range", side, row, col)
			}
			hasAccent := cells[col].fg == accent
			if hasAccent != wantAccent {
				t.Fatalf("%s row %d col %d fg=%q want accent=%v", side, row, col, cells[col].fg, wantAccent)
			}
		}
	}
	contentRow := 2
	bottomRow := len(lines) - 2
	switch {
	case focusedLeft:
		check([]int{1}, 0, true, "left top")
		check([]int{1}, dividerCol, true, "left top junction")
		check([]int{1}, width-1, false, "right top")
		check([]int{contentRow}, 0, true, "left outer")
		check([]int{contentRow}, dividerCol, true, "shared divider")
		check([]int{contentRow}, width-1, false, "right outer")
		check([]int{bottomRow}, 0, true, "left bottom")
		check([]int{bottomRow}, dividerCol, true, "left bottom junction")
		check([]int{bottomRow}, width-1, false, "right bottom")
	default:
		check([]int{1}, 0, false, "left top")
		check([]int{1}, dividerCol, true, "right top junction")
		check([]int{1}, width-1, true, "right top")
		check([]int{contentRow}, 0, false, "left outer")
		check([]int{contentRow}, dividerCol, true, "shared divider")
		check([]int{contentRow}, width-1, true, "right outer")
		check([]int{bottomRow}, 0, false, "left bottom")
		check([]int{bottomRow}, dividerCol, true, "right bottom junction")
		check([]int{bottomRow}, width-1, true, "right bottom")
	}
}

func TestRailFocusUsesDotAndFourSidedAccentBorder(t *testing.T) {
	withForcedColor(t, true)
	t.Cleanup(func() { _ = SetOperatorTheme(OperatorThemeDefault) })
	t.Setenv("NO_COLOR", "")
	if err := SetOperatorTheme("dark"); err != nil {
		t.Fatal(err)
	}
	assertMain := func(t *testing.T, m operatorModel, title string) {
		t.Helper()
		plain := strings.Split(ansi.Strip(m.View()), "\n")
		top := plain[1]
		if strings.Contains(top, "● Views") {
			t.Fatalf("unfocused Views title has dot: %q", top)
		}
		if !strings.Contains(top, "● "+title) {
			t.Fatalf("focused main title missing dot %q: %q", title, top)
		}
		assertRailFocusBorder(t, strings.Split(m.View(), "\n"), false)
	}
	assertRail := func(t *testing.T, m operatorModel, title string) {
		t.Helper()
		raw := m.View()
		plain := strings.Split(ansi.Strip(raw), "\n")
		top := plain[1]
		if !strings.Contains(top, "● Views") {
			t.Fatalf("focused Views title missing dot: %q", top)
		}
		if strings.Contains(top, "● "+title) {
			t.Fatalf("unfocused main title has dot %q: %q", title, top)
		}
		assertRailFocusBorder(t, strings.Split(raw, "\n"), true)
	}

	l1 := railFocusL1(t, "security", 120, 36)
	assertMain(t, l1, "Security")
	assertRail(t, railFocusKey(t, l1, "tab"), "Security")

	l2 := railFocusL2(t, 120, 40)
	assertMain(t, l2, "@nginx · NGINX · Overview")
	assertRail(t, railFocusKey(t, l2, "tab"), "@nginx · NGINX · Overview")
}

func TestRailFocusL2PersistentViewsTreeAndScrollCue(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.ctx = context.Background()
	view := ansi.Strip(m.View())
	lines := strings.Split(view, "\n")
	if len(lines) != 24 {
		t.Fatalf("height %d", len(lines))
	}
	if !strings.Contains(lines[1], "╭─ Views") {
		t.Fatalf("missing persistent Views tree title: %q", lines[1])
	}
	if !strings.Contains(lines[1], "┬─ ● @nginx · NGINX · Overview") {
		t.Fatalf("missing focused main title: %q", lines[1])
	}
	for _, want := range []string{"@nginx ▾", "o Overview", "a Actions", "l Logs", "d Deps", "e Endpoints", "v Variables", "p Access"} {
		if !strings.Contains(view, want) {
			t.Fatalf("persistent Views tree missing %q\n%s", want, view)
		}
	}
	if !strings.Contains(view, "▌    o Overview") {
		t.Fatalf("active section not marked in Views tree\n%s", view)
	}
	if strings.Contains(view, "Sections") || strings.Contains(view, "╭─ Sections") {
		t.Fatalf("old Sections rail title remained\n%s", view)
	}
	hidden := len(m.l2RailEntries()) - (m.height - 4)
	if hidden <= 0 {
		t.Fatalf("fixture expected to overflow rail: entries=%d", len(m.l2RailEntries()))
	}
	cue := fmt.Sprintf("↓ %d more", hidden)
	if !strings.Contains(view, cue) {
		t.Fatalf("missing scroll cue %q\n%s", cue, view)
	}
	scrolled := railFocusKey(t, railFocusKey(t, m, "tab"), "end")
	scrolledView := ansi.Strip(scrolled.View())
	if !strings.Contains(scrolledView, "k Secrets") {
		t.Fatalf("scrolled Views tree did not reveal Secrets\n%s", scrolledView)
	}
	upCue := fmt.Sprintf("↑ %d more", hidden)
	if !strings.Contains(scrolledView, upCue) {
		t.Fatalf("missing upward scroll cue %q\n%s", upCue, scrolledView)
	}
	if m.railFocused {
		t.Fatal("fixture unexpectedly started on rail")
	}
}

func TestRailFocusOverlaysKeepPersistentViewsTree(t *testing.T) {
	cases := []struct{ name, key, title string }{
		{"help", "?", "Keyboard help"},
		{"settings", ",", "Settings"},
		{"palette", ":", "Command palette"},
	}
	for _, base := range []string{"l1", "l2"} {
		for _, tc := range cases {
			t.Run(base+"/"+tc.name, func(t *testing.T) {
				var m operatorModel
				if base == "l1" {
					m = stackRunningFixture()
					m.ctx = context.Background()
				} else {
					m = railFocusL2(t, 80, 24)
					m.journey = "detail"
				}
				m.width, m.height = 80, 24
				if base == "l2" && tc.name == "settings" {
					m.settingsOpen = true
				} else {
					m = railFocusKey(t, m, tc.key)
				}
				view := ansi.Strip(m.View())
				lines := strings.Split(view, "\n")
				if len(lines) != m.height {
					t.Fatalf("height %d want %d", len(lines), m.height)
				}
				if !strings.Contains(lines[1], "╭─ Views") {
					t.Fatalf("overlay %s lost persistent Views tree: %q", tc.name, lines[1])
				}
				if !strings.Contains(lines[1], "┬─ ● "+tc.title) {
					t.Fatalf("overlay %s missing focused title %q: %q", tc.name, tc.title, lines[1])
				}
				if strings.Contains(lines[1], "● Views") {
					t.Fatalf("overlay %s focused Views instead of main panel: %q", tc.name, lines[1])
				}
				if base == "l2" {
					for _, want := range []string{"@nginx ▾", "o Overview", "l Logs", "p Access"} {
						if !strings.Contains(view, want) {
							t.Fatalf("L2 overlay %s lost tree entry %q\n%s", tc.name, want, view)
						}
					}
				} else {
					for _, want := range []string{"1 Stack ▾", "› Services", "Graph"} {
						if !strings.Contains(view, want) {
							t.Fatalf("L1 overlay %s lost tree entry %q\n%s", tc.name, want, view)
						}
					}
				}
			})
		}
	}
}

func TestRailFocusNavigationInvariants(t *testing.T) {
	t.Run("esc restores original L1 position", func(t *testing.T) {
		m := stackFixture()
		m.ctx = context.Background()
		m.row, m.scroll = 1, 1
		m = railFocusKey(t, m, "enter")
		if m.navigationLevel() != 2 || m.service != "demo-web" {
			t.Fatalf("Enter did not open service: level=%d service=%q", m.navigationLevel(), m.service)
		}
		m = railFocusKey(t, m, "right")
		if m.journey != "lifecycle" || m.navigationLevel() != 2 {
			t.Fatalf("section letter/right did not stay on service: %s L%d", m.journey, m.navigationLevel())
		}
		m = railFocusKey(t, m, "esc")
		if m.navigationLevel() != 1 || m.journey != "overview" || m.service != "" || m.row != 1 || m.scroll != 1 {
			t.Fatalf("Esc lost original position: level=%d journey=%s service=%q row=%d scroll=%d", m.navigationLevel(), m.journey, m.service, m.row, m.scroll)
		}
	})

	t.Run("l2 digits do not jump L1 views", func(t *testing.T) {
		m := railFocusL2(t, 120, 40)
		for _, digit := range []string{"1", "2", "3", "4", "5", "6"} {
			next := railFocusKey(t, m, digit)
			if next.navigationLevel() != 2 || next.journey != m.journey || next.service != m.service || next.row != m.row || next.railFocused {
				t.Fatalf("L2 digit %s escaped the service item: journey=%s service=%q row=%d level=%d", digit, next.journey, next.service, next.row, next.navigationLevel())
			}
		}
	})

	t.Run("l2 section letters jump sections", func(t *testing.T) {
		for _, section := range operatorServiceSections {
			m := railFocusL2(t, 120, 40)
			next := railFocusKey(t, m, section.Key)
			if next.navigationLevel() != 2 || next.service != m.service || next.journey != section.Journey || next.railFocused {
				t.Fatalf("L2 section %s did not stay inside service: journey=%s service=%q level=%d", section.Key, next.journey, next.service, next.navigationLevel())
			}
		}
	})
}
