package app

import (
	"context"
	"strings"
	"sync/atomic"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func navigationKey243(m operatorModel, key tea.KeyMsg) operatorModel {
	next, _ := m.Update(key)
	return next.(operatorModel)
}
func navigationRune243(m operatorModel, key string) operatorModel {
	return navigationKey243(m, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(key)})
}

func TestNavigation243RootDigitsAndArrowsStayAtL1(t *testing.T) {
	for i, want := range operatorRoots {
		m := stackFixture()
		m.ctx = context.Background()
		m = navigationRune243(m, string(rune('1'+i)))
		if m.journey != want || m.service != "" || m.navigationLevel() != 1 {
			t.Fatalf("digit %d went to %s/%s L%d", i+1, m.journey, m.service, m.navigationLevel())
		}
		original := m
		previous := navigationKey243(m, tea.KeyMsg{Type: tea.KeyLeft})
		if previous.journey != want || previous.service != "" || previous.navigationLevel() != 1 || previous.railFocused {
			t.Fatal("left arrow on Main navigated away")
		}
		m = original
		m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRight})
		if m.journey != want || m.service != "" || m.navigationLevel() != 1 || m.railFocused {
			t.Fatal("right arrow on Main navigated away")
		}
	}
}
func TestNavigation243ServiceDigitsAndSectionsStayInsideItem(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.row = 1
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationLevel() != 2 || m.service != "demo-web" {
		t.Fatalf("Enter failed %s L%d", m.service, m.navigationLevel())
	}
	m.loading = false
	m.acceptPageSelection(m.ticket())
	for _, digit := range []string{"1", "2", "3", "4", "5", "6"} {
		next := navigationRune243(m, digit)
		if next.journey != m.journey || next.service != m.service || next.row != m.row {
			t.Fatalf("L2 digit %s navigated", digit)
		}
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyRight}, {Type: tea.KeyLeft}, {Type: tea.KeyRunes, Runes: []rune("]")}, {Type: tea.KeyRunes, Runes: []rune("[")}} {
		next := navigationKey243(m, key)
		if next.journey != m.journey || next.service != m.service || next.navigationLevel() != 2 || next.railFocused {
			t.Fatalf("%s on Main escaped the item", key.String())
		}
	}
	m = navigationRune243(m, "a")
	if m.journey != "lifecycle" || m.service != "demo-web" {
		t.Fatal("section letter must select Actions inside item")
	}
	m.loading = false
	m.acceptPageSelection(m.ticket())
	m = navigationRune243(m, "o")
	if m.journey != "detail" || m.detailTab != 0 || m.service != "demo-web" {
		t.Fatal("Overview section letter must restore Overview within same item")
	}
	m.loading = false
	m.acceptPageSelection(m.ticket())
	m = navigationRune243(m, "l")
	if m.journey != "logs" || m.service != "demo-web" {
		t.Fatal("Logs section letter must select Logs")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 1 || m.journey != "overview" || m.row != 1 || m.service != "" {
		t.Fatalf("Esc lost original Stack selection: %s row %d", m.journey, m.row)
	}
}
func TestNavigation243TaskEscapeAndReservedLiteral(t *testing.T) {
	m := operatorModel{journey: "config", service: "demo", focus: 1, row: 7, scroll: 4, draft: operatorDraft{Dirty: true, Action: "config_patch", Text: "", Cursor: 0}}
	m.navigationTaskOrigin = &operatorNavigationFrame{Journey: "config", Service: "demo", Row: 7, Scroll: 4}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyCtrlV})
	m = navigationRune243(m, "q")
	if m.draft.Text != "q" || m.navigationLevel() != 3 {
		t.Fatal("quoted reserved rune did not remain task data")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.journey != "config" || m.row != 7 || m.scroll != 4 {
		t.Fatal("task Escape lost section selection")
	}
}
func TestNavigation243FootersAndInspectionAreScoped(t *testing.T) {
	for _, level := range []int{1, 2, 3} {
		m := operatorModel{journey: "overview", focus: 1, width: 80, height: 24}
		if level >= 2 {
			m.service = "demo"
			m.journey = "config"
		}
		if level == 3 {
			m.draft.Dirty = true
		}
		view := m.View()
		if level == 2 {
			if strings.Contains(view, "L2 ·") || strings.Contains(view, "[c Config]") || strings.Contains(view, "Ctrl+C") {
				t.Fatalf("L2 service rendered retired chrome/footer: %s", view)
			}
			for _, want := range []string{"SL Service Lasso", "demo", "▌    c Config", "F5 refresh", "Esc back", "? help"} {
				if !strings.Contains(view, want) {
					t.Fatalf("L2 service missing %q: %s", want, view)
				}
			}
		} else if level == 3 {
			if !strings.Contains(view, "L3") || strings.Contains(view, "Ctrl+C") || !strings.Contains(view, "Esc back") {
				t.Fatalf("L3 missing scoped service chrome/footer: %s", view)
			}
		} else if !strings.Contains(view, "Stack › Services") || !strings.Contains(view, "SL  Service Lasso") || !strings.Contains(view, "◌ Connecting…") || !strings.Contains(view, "F5 retry") || !strings.Contains(view, ", settings") || !strings.Contains(view, ": palette") || !strings.Contains(view, "q quit") || !strings.Contains(view, "? help") || strings.Contains(view, "L1 · Stack") {
			t.Fatalf("L%d missing Stack header/rail/offline footer", level)
		}
		if level > 1 && strings.Contains(m.navigationFooter(), "1–6") {
			t.Fatal("digits advertised outside L1")
		}
		if level == 3 && (m.navigationTabs() != "" || strings.Contains(view, "Config tabs:")) {
			t.Fatal("task shows outer tabs")
		}
	}
	m := operatorModel{journey: "detail", service: "demo", width: 40, height: 8, navigationInspection: "evil\x1b[2J\n" + strings.Repeat("x", 100)}
	view := m.View()
	if strings.Contains(view, "\x1b") {
		t.Fatal("inspection emitted terminal control")
	}
	for _, line := range strings.Split(view, "\n") {
		if len([]rune(line)) > 40 {
			t.Fatal("inspection overflow")
		}
	}
}

func TestNavigation243PaletteLeavesInspectionAndRetainsReturnFrame(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.row = 1
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	m.navigationInspection = "old task"
	m.navigationInspectionAction = "instance"
	m.navigationTaskOpen = true
	m = navigationRune243(m, ":")
	m.palette.Query = "config"
	m.palette.Selected = 0
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationInspection != "" || m.navigationInspectionAction != "" || m.navigationLevel() != 2 || m.journey != "config" {
		t.Fatal("palette failed to leave task")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.journey != "overview" || m.row != 1 {
		t.Fatal("palette lost originating Stack row")
	}
}

func TestNavigation243ContinuousRoundTripRestoresObservedItem(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.row = 1
	m.scroll = 1
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	// Admit the loader's current selected-service detail before entering a read task.
	m.detail = serviceDetailsModel(80, 24).detail
	m.detail.Summary.ServiceID = m.service
	m.loading = false
	m.acceptPageSelection(m.ticket())
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationLevel() != 3 {
		t.Fatal("L2 Enter did not open focused read task")
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyLeft}, {Type: tea.KeyRight}} {
		next := navigationKey243(m, key)
		if next.service != m.service || next.journey != m.journey {
			t.Fatal("L3 arrow escaped task")
		}
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.journey != "detail" || m.row != 0 {
		t.Fatal("L3 Esc did not restore section row")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 1 || m.row != 1 || m.scroll != 1 || m.journey != "overview" {
		t.Fatal("L2 Esc did not restore observed Stack row")
	}
}

func TestNavigation243AdvertisedGlobalKeysDispatchAtEveryLevel(t *testing.T) {
	for _, level := range []int{1, 2, 3} {
		base := operatorModel{journey: "overview", focus: 1, width: 80, height: 24}
		if level >= 2 {
			base.journey = "config"
			base.service = "demo"
		}
		if level == 3 {
			base.navigationInspection = "Read-only task"
		}
		help := navigationRune243(base, "?")
		if !help.helpOpen {
			t.Fatalf("L%d advertised help not handled", level)
		}
		for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlK}, {Type: tea.KeyRunes, Runes: []rune(":")}} {
			palette := navigationKey243(base, key)
			if palette.palette == nil {
				t.Fatalf("L%d advertised palette not handled", level)
			}
		}
		for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlC}, {Type: tea.KeyRunes, Runes: []rune("q")}} {
			_, cmd := base.Update(key)
			if cmd == nil {
				t.Fatalf("L%d advertised exit not handled", level)
			}
			if _, ok := cmd().(tea.QuitMsg); !ok {
				t.Fatalf("L%d exit not quit", level)
			}
		}
	}
}

func TestNavigation243PaletteRetainsDispatchedTaskCustody(t *testing.T) {
	for _, kind := range []string{"catalog", "register", "restore"} {
		m := stackFixture()
		m.ctx = context.Background()
		m.service = "demo-api"
		m.journey = "config"
		switch kind {
		case "catalog":
			m.catalogInstall = &operatorCatalogInstall{Sent: true}
		case "register":
			m.registerForm = &operatorRegisterForm{Sent: true}
		case "restore":
			m.configHistory.Restore = &operatorConfigRestore{Sent: true}
		}
		m = navigationRune243(m, ":")
		m.palette.Query = "overview"
		m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
		if !m.navigationRetainedTaskPending() || !m.mutationBlocked() || m.navigationLevel() != 1 {
			t.Fatalf("%s original dispatched task lost custody or captured new view", kind)
		}
	}
}

func TestNavigation243CatalogResponseAfterPaletteJumpKeepsOriginalOperation(t *testing.T) {
	var executes atomic.Int32
	binding := selectedOperatorTestContext("a")
	m := catalogAppModel(t, catalogAppHandler(t, binding, true, false, &executes), true, false)
	prepareCatalogInstall(t, &m)
	m.catalogInstall.Text = *m.catalogInstall.Preview.Confirmation.PhraseKey
	next, submit := m.Update(tea.KeyMsg{Type: tea.KeyEnter})
	m = next.(operatorModel)
	if submit == nil || !m.catalogInstall.Sent {
		t.Fatal("confirmed original request not dispatched")
	}
	original := m.catalogInstall
	m = navigationRune243(m, ":")
	m.palette.Query = "overview"
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.catalogInstall != original || !m.mutationBlocked() {
		t.Fatal("jump lost request ownership")
	}
	next, poll := m.Update(submit())
	m = next.(operatorModel)
	if executes.Load() != 1 || m.operation == nil || m.operation.Operation.OperationID != "operation" || m.catalogInstall != nil || poll == nil {
		t.Fatal("original async response was not admitted after jump")
	}
	settled := catalogAppOperation()
	outcome := "succeeded"
	settled.Status, settled.Phase, settled.Outcome = "succeeded", "completed", &outcome
	m.pollInFlight = true
	m.pollRequest++
	next, _ = m.Update(operatorPoll{Epoch: m.epoch, Sequence: m.pollRequest, ID: "operation", Binding: binding, Readback: api.OperatorReadback{Operation: settled}})
	m = next.(operatorModel)
	if executes.Load() != 1 || m.operation.Operation.OperationID != "operation" || m.operation.Operation.Status != "succeeded" {
		t.Fatal("settled original readback lost or replayed")
	}
}

func TestNavigation243FooterOmitsLockedItemRowKeys(t *testing.T) {
	m := operatorModel{journey: "catalog", navigationParent: &operatorNavigationFrame{Journey: "catalog"}, navigationItem: "selected"}
	if strings.Contains(m.navigationFooter(), "↑/↓") {
		t.Fatal("locked single-item section advertises row movement")
	}
	root := operatorModel{journey: "overview"}
	if !strings.Contains(root.navigationFooter(), "F5/Ctrl+R refresh") {
		t.Fatal("root refresh key missing")
	}
}

func TestNavigation243OrdinaryPaletteConfigKeepsHistoryKey(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m = navigationRune243(m, ":")
	m.palette.Query = "config"
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	m.loading = false
	next, read := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("b")})
	m = next.(operatorModel)
	if read == nil || m.configTab != 1 || m.navigationTasksRetired {
		t.Fatal("ordinary palette jump blocked local history key")
	}
}

func TestNavigation243SettledRetainedTaskRestoresLocalKeys(t *testing.T) {
	m := stackFixture()
	m.ctx = context.Background()
	m.journey = "config"
	m.navigationTasksRetired = true
	next, read := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("b")})
	m = next.(operatorModel)
	if read == nil || m.configTab != 1 || m.navigationTasksRetired {
		t.Fatal("settled task blocked local keys")
	}
}
func TestNavigation243SessionSwitchReturnsToRootLevel(t *testing.T) {
	m := operatorModel{journey: "instances", navigationParent: &operatorNavigationFrame{Journey: "instances"}, navigationItem: "selected", navigationItemID: "old", navigationTaskOpen: true}
	m.applySessionConnection(nil, "new")
	if m.navigationLevel() != 1 || m.journey != "overview" || m.navigationParent != nil || m.navigationItemID != "" {
		t.Fatal("session imported prior navigation")
	}
}
func TestNavigation243EscapeRetainsSentOwnersAndClosesRestoreTask(t *testing.T) {
	for _, kind := range []string{"catalog", "register", "restore"} {
		m := operatorModel{journey: "config", service: "demo", focus: 1, row: 4, scroll: 2, navigationTaskOpen: true}
		m.navigationTaskOrigin = &operatorNavigationFrame{Journey: "config", Service: "demo", Row: 4, Scroll: 2}
		switch kind {
		case "catalog":
			m.catalogInstall = &operatorCatalogInstall{Sent: true}
		case "register":
			m.registerForm = &operatorRegisterForm{Sent: true}
		case "restore":
			m.configHistory.Restore = &operatorConfigRestore{Sent: true}
			m.configHistory.Diff = &api.OperatorConfigDiff{}
		}
		m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
		if m.navigationLevel() != 2 || !m.navigationRetainedTaskPending() || m.row != 4 || m.scroll != 2 || m.configHistory.Diff != nil {
			t.Fatalf("%s Escape lost custody or stayed L3", kind)
		}
	}
	m := operatorModel{journey: "config", service: "demo", loading: true, configHistory: operatorConfigHistoryState{Restore: &operatorConfigRestore{}, Diff: &api.OperatorConfigDiff{}}}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.navigationLevel() != 2 || m.loading || m.configHistory.Restore != nil || m.configHistory.Diff != nil {
		t.Fatal("Escape did not close whole restore task")
	}
}

func TestNavigation243ExactJourneyAliasWinsOverFuzzyService(t *testing.T) {
	p := operatorPalette{Query: "fleet", Items: []operatorPaletteItem{{Label: "L2 · Stack > a-fleet-dependent > Overview", Search: "a-fleet-dependent", Journey: "detail", Service: "a-fleet-dependent"}, {Label: "L1 · Fleet", Search: "L1 · Fleet fleet", Journey: "fleet"}}}
	if got := p.matches(); len(got) != 2 || got[0].Journey != "fleet" {
		t.Fatal("exact journey alias lost to fuzzy service")
	}
}

func TestNavigation243SectionLettersRetirePendingDetailRead(t *testing.T) {
	m := serviceDetailsModel(80, 24)
	m.ctx = context.Background()
	_, discovery, _ := terminalRefreshFixture(t)
	m.discovery = &discovery
	m.loading = true
	old := m.ticket()
	next, read := m.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("a")})
	m = next.(operatorModel)
	if read == nil || m.journey != "lifecycle" || m.service != "@nginx" || m.current(old) {
		t.Fatal("letter did not retire pending detail and start scoped read")
	}
	next, _ = m.Update(operatorLoaded{Ticket: old, Data: *serviceDetailsModel(80, 24).detail})
	m = next.(operatorModel)
	if m.journey != "lifecycle" || !m.loading || m.lifecycle != nil {
		t.Fatal("retired detail reply published into newer section")
	}
	if command := m.beginEdit(); command != nil || m.draft.Dirty {
		t.Fatal("pending section admitted a mutation")
	}
}

func TestNavigation243ExactServiceQuerySelectsAccurateOverviewOnce(t *testing.T) {
	for _, inside := range []bool{false, true} {
		m := stackFixture()
		m.service = "demo-api"
		if inside {
			m.journey = "detail"
		}
		m.openPalette()
		m.palette.Query = "demo-api"
		items := m.palette.matches()
		if len(items) == 0 || items[0].Journey != "detail" || items[0].Label != "L2 · Stack > demo-api > Overview" {
			t.Fatal("exact service query did not select actual Overview destination")
		}
		count := 0
		for _, item := range items {
			if item.Service == "demo-api" && item.Journey == "detail" {
				count++
			}
		}
		if count != 1 {
			t.Fatalf("Overview duplicated %d times", count)
		}
	}
}

type navigationProfileConnections243 struct {
	current string
	calls   int
}

func (c *navigationProfileConnections243) Names() []string { return []string{"first", "second"} }
func (c *navigationProfileConnections243) Current() string { return c.current }
func (c *navigationProfileConnections243) Switch(name string) (*api.Client, error) {
	c.current = name
	c.calls++
	return nil, nil
}
func TestNavigation243ConfiguredProfilesAreInstancesLocalAndRestoreRoot(t *testing.T) {
	key := tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("c"), Alt: true}
	for _, journey := range []string{"overview", "detail", "instances"} {
		connections := &navigationProfileConnections243{current: "first"}
		m := operatorModel{journey: journey, service: "demo", connection: "first", connections: connections, ctx: context.Background(), focus: 1}
		if journey == "instances" {
			m.navigationParent = &operatorNavigationFrame{Journey: "instances"}
		}
		next, command := m.Update(key)
		m = next.(operatorModel)
		if command != nil || connections.calls != 0 || strings.Contains(m.navigationFooter(), "Alt+C") {
			t.Fatal("profile binding escaped L1 Instances")
		}
	}
	connections := &navigationProfileConnections243{current: "first"}
	m := operatorModel{journey: "instances", connection: "first", connections: connections, ctx: context.Background(), epoch: 4, row: 3, saved: []byte("original opaque durable record")}
	if !strings.Contains(m.navigationFooter(), "Alt+C profile") || !strings.Contains(m.operatorHelpView(), "Alt+C") {
		t.Fatal("Instances profile binding not discoverable")
	}
	next, boot := m.Update(key)
	m = next.(operatorModel)
	if boot == nil || connections.calls != 1 || m.connection != "second" || m.epoch != 5 || m.navigationLevel() != 1 || m.journey != "overview" || m.row != 0 || string(m.saved) != "original opaque durable record" {
		t.Fatal("profile switch lost durable custody or did not restore new root")
	}
	blocked := operatorModel{journey: "instances", connection: "first", connections: connections, navigationTasksRetired: true, catalogInstall: &operatorCatalogInstall{Sent: true}}
	next, command := blocked.Update(key)
	blocked = next.(operatorModel)
	if command != nil || connections.calls != 1 || blocked.catalogInstall == nil || !blocked.catalogInstall.Sent {
		t.Fatal("profile cycle bypassed original sent custody")
	}
}

func TestNavigation243RetainedTaskBlocksSectionKeysAndKeepsStatusKeys(t *testing.T) {
	_, discovery, _ := terminalRefreshFixture(t)
	base := operatorModel{journey: "logs", service: "demo", row: 3, scroll: 2, focus: 1, ctx: context.Background(), navigationTaskOpen: true, draft: operatorDraft{Sent: true}, discovery: &discovery}
	keys := []tea.KeyMsg{{Type: tea.KeyUp}, {Type: tea.KeyDown}, {Type: tea.KeyLeft}, {Type: tea.KeyRight}, {Type: tea.KeyHome}, {Type: tea.KeyEnd}, {Type: tea.KeyTab}, {Type: tea.KeyEnter}}
	for _, r := range []string{"1", "f", "n", "e"} {
		keys = append(keys, tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune(r)})
	}
	for _, key := range keys {
		next, cmd := base.Update(key)
		m := next.(operatorModel)
		if cmd != nil || m.journey != base.journey || m.service != base.service || m.row != 3 || m.scroll != 2 || m.filter() != base.filter() {
			t.Fatalf("retained L3 leaked %s into section", key.String())
		}
	}
	if footer := base.navigationFooter(); strings.Contains(footer, "Enter") || !strings.Contains(footer, "r status") {
		t.Fatal("retained task footer advertises field keys")
	}
	next, _ := base.Update(tea.KeyMsg{Type: tea.KeyRunes, Runes: []rune("r")})
	refreshed := next.(operatorModel)
	if refreshed.selection == base.selection || refreshed.row != 3 || refreshed.navigationLevel() != 3 {
		t.Fatal("retained task lost scoped read-status refresh")
	}
	base.row = 8
	base.navigationTaskOrigin = &operatorNavigationFrame{Journey: "logs", Service: "demo", Row: 3, Scroll: 2}
	returned := navigationKey243(base, tea.KeyMsg{Type: tea.KeyEsc})
	if returned.navigationLevel() != 2 || returned.row != 3 || !returned.draft.Sent {
		t.Fatal("retained task Escape lost original owner/section")
	}
}

func TestNavigation243GlobalHelpLayersAbovePaletteWithoutLosingQuery(t *testing.T) {
	base := stackFixture()
	base.openPalette()
	base.palette.Query = "fleet"
	opened := navigationRune243(base, "?")
	if !opened.helpOpen || !strings.Contains(opened.View(), "Keyboard help") || strings.Contains(opened.View(), "Command palette") {
		t.Fatal("global Help remained hidden behind palette")
	}
	closed := navigationKey243(opened, tea.KeyMsg{Type: tea.KeyEsc})
	if closed.helpOpen || closed.palette == nil || closed.palette.Query != "fleet" || closed.journey != base.journey || !strings.Contains(closed.View(), "Command palette") {
		t.Fatal("Help Escape lost palette/query or navigated")
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlK}, {Type: tea.KeyRunes, Runes: []rune(":")}} {
		returned := navigationKey243(opened, key)
		if returned.helpOpen || returned.palette == nil || returned.palette.Query != "fleet" || !strings.Contains(returned.View(), "Command palette") {
			t.Fatal("palette global did not return from Help to existing query")
		}
	}
	for _, key := range []tea.KeyMsg{{Type: tea.KeyCtrlC}, {Type: tea.KeyRunes, Runes: []rune("q")}} {
		help := navigationKey243(opened, tea.KeyMsg{Type: tea.KeyCtrlV})
		_, quit := help.Update(key)
		if quit == nil {
			t.Fatal("Help lost global exit")
		}
		if _, ok := quit().(tea.QuitMsg); !ok {
			t.Fatal("Help exit did not quit")
		}
	}
}
