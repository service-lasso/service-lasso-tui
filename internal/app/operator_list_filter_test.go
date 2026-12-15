package app

import (
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestListFilterCountCanonicalSelectionAndClear(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.row = 1
	updated, command := model.Update(registryKey("/"))
	model = updated.(operatorModel)
	if command != nil || !model.listFilter.Focused || model.navigationLevel() != 3 {
		t.Fatal("local filter did not focus without a request")
	}
	updated, command = model.Update(registryKey("enb"))
	model = updated.(operatorModel)
	if command != nil || model.row != 0 || !strings.Contains(ansi.Strip(model.View()), "1/2") {
		t.Fatalf("fuzzy match/count or canonical source row failed: row=%d filter=%+v level=%d rows=%v visible=%s", model.row, model.listFilter, model.navigationLevel(), model.rowLines(), ansi.Strip(model.View()))
	}
	updated, _ = model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 2 || model.draft.Dirty {
		t.Fatal("accept filter opened a field editor")
	}
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.listFilter != nil || model.row != 2 || model.navigationLevel() != 1 || model.journey != "overview" {
		t.Fatal("accepted L2 filter consumed Esc instead of returning to L1")
	}
}
func TestListFilterTextSymbolsAndNoMatchNeverEdit(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.beginListFilter()
	for _, key := range []string{"q", "?", ":", "c", "9"} {
		updated, command := model.Update(registryKey(key))
		model = updated.(operatorModel)
		if command != nil || model.journey != "config" || model.helpOpen || model.palette != nil {
			t.Fatal("focused filter text escaped its scope")
		}
	}
	if model.listFilter.Query != "q?:c9" {
		t.Fatal(model.listFilter.Query)
	}
	updated, _ := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	updated, command := model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	if command != nil || model.draft.Dirty || model.navigationLevel() != 2 {
		t.Fatalf("zero matches edited hidden source row: level=%d filter=%+v dirty=%v command=%v", model.navigationLevel(), model.listFilter, model.draft.Dirty, command != nil)
	}
}
func TestListFilterLiveReorderRestoresTypedIdentity(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.journey = "inbox"
	model.service = ""
	model.row = 1
	model.inbox.Rows = []api.OperatorInboxRow{{RowID: "a", Summary: "alpha"}, {RowID: "b", Summary: "bravo"}}
	model.acceptPageSelection(model.ticket())
	model.beginListFilter()
	model.listFilter.Query = "alp"
	model.selectFilterMatch()
	model.inbox.Rows[0], model.inbox.Rows[1] = model.inbox.Rows[1], model.inbox.Rows[0]
	model.clearListFilter()
	if model.row != 1 || model.inbox.Rows[model.row].RowID != "a" {
		t.Fatal("clear retargeted selected identity after live reorder")
	}
}

func TestListFilterBackspaceKeepsGraphemes(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.beginListFilter()
	model.listFilter.Query = "a👩‍💻"
	model.handleListFilterKey(registryKey("backspace"))
	if model.listFilter.Query != "a" {
		t.Fatal("filter backspace split joined emoji")
	}
	model.listFilter.Query = "e\u0301"
	model.handleListFilterKey(registryKey("backspace"))
	if model.listFilter.Query != "" {
		t.Fatal("filter backspace split combining sequence")
	}
}

func TestFocusedFilterEscapeReturnsOneLevelAndKeepsSelectedRow(t *testing.T) {
	model := configWorkspaceFixture(t)
	updated, _ := model.Update(registryKey("/"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("enb"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 2 || model.listFilter != nil || model.journey != "config" || model.row != 0 {
		t.Fatal("focused L3 filter Escape lost selected row or skipped L2")
	}
	updated, _ = model.Update(registryKey("/"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("enb"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("/"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 2 || model.listFilter != nil || model.row != 0 {
		t.Fatal("reopened filter clear did not follow L3 to L2")
	}
}
func TestAcceptedRootFilterEscapeClearsAtL1(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.journey = "inbox"
	model.service = ""
	model.navigationParent = nil
	model.row = 0
	model.inbox.Rows = []api.OperatorInboxRow{{RowID: "a", Summary: "alpha"}, {RowID: "b", Summary: "bravo"}}
	model.acceptPageSelection(model.ticket())
	updated, _ := model.Update(registryKey("/"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("alp"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("enter"))
	model = updated.(operatorModel)
	updated, _ = model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 1 || model.journey != "inbox" || model.listFilter != nil || model.row != 0 {
		t.Fatal("accepted root filter Escape navigated or lost selection")
	}
}

func TestListFilterKeepsCurrentReadAndCustodyNotices(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.custodyWarning = "Retained operation custody"
	model.errorText = "Current read unavailable"
	model.beginListFilter()
	visible := ansi.Strip(model.View())
	if !strings.Contains(visible, "Retained operation custody") || !strings.Contains(visible, "Current read unavailable") {
		t.Fatal("local filter hid the current read/custody notices")
	}
}

func TestRootListFilterDoesNotReplaceTheOpenedL2Item(t *testing.T) {
	model := configWorkspaceFixture(t)
	model.journey = "inbox"
	model.service = ""
	model.navigationParent = nil
	model.row = 0
	model.inbox.Rows = []api.OperatorInboxRow{{RowID: "a", Summary: "alpha"}, {RowID: "b", Summary: "bravo"}}
	model.acceptPageSelection(model.ticket())
	for _, key := range []string{"/", "brav", "enter", "enter"} {
		updated, _ := model.Update(registryKey(key))
		model = updated.(operatorModel)
	}
	if model.navigationLevel() != 2 || model.useListFilterView() || !strings.Contains(model.navigationItem, "bravo") {
		t.Fatal("L1 filter leaked into the selected L2 item")
	}
	updated, _ := model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 1 || model.row != 1 || model.listFilter != nil {
		t.Fatal("L2 item Escape lost canonical filtered selection")
	}
}
func TestEmptyFilterNoticeDoesNotLeakToParent(t *testing.T) {
	model := configWorkspaceFixture(t)
	for _, key := range []string{"/", "no-such-field", "enter", "enter"} {
		updated, _ := model.Update(registryKey(key))
		model = updated.(operatorModel)
	}
	if model.warning != "" || model.listFilter.Notice == "" || model.bindingAllowed("enter") {
		t.Fatal("empty filter used a global warning or advertised a hidden row action")
	}
	updated, _ := model.Update(registryKey("esc"))
	model = updated.(operatorModel)
	if model.navigationLevel() != 1 || model.warning != "" || model.listFilter != nil {
		t.Fatal("filter-local error escaped to the parent")
	}
}
