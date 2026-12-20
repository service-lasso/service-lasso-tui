package app

import (
	"context"
	"fmt"
	"strings"
	"testing"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func TestNavigation256EmptyPeersCycleAtL1(t *testing.T) {
	for _, start := range []string{"inbox", "security"} {
		for _, size := range [][2]int{{80, 24}, {120, 36}} {
			t.Run(fmt.Sprintf("%s-%dx%d", start, size[0], size[1]), func(t *testing.T) {
				m := operatorModel{ctx: context.Background(), journey: start, focus: 1, width: size[0], height: size[1]}
				sections := m.navigationSections()
				m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyTab})
				if !m.railFocused || !m.bindingAllowed("]") {
					t.Fatalf("peer bracket binding missing while Views focused: %s / %s", m.navigationTabs(), m.navigationFooter())
				}
				for _, section := range append(sections[1:], sections[0]) {
					m = navigationRune243(m, "]")
					if m.journey != section.Journey || m.navigationLevel() != 1 || !m.railFocused {
						t.Fatalf("got %s L%d rail=%v want %s L1 in Views", m.journey, m.navigationLevel(), m.railFocused, section.Journey)
					}
					entries := m.l1RailEntries()
					if m.l1RailCursor < 0 || m.l1RailCursor >= len(entries) || entries[m.l1RailCursor].Journey != section.Journey || !entries[m.l1RailCursor].Active {
						t.Fatalf("rail cursor %d did not track active %s: %+v", m.l1RailCursor, section.Journey, entries)
					}
					if !strings.Contains(m.operatorTabs(size[0]-4), "["+section.Label+"]") {
						t.Fatalf("missing current peer or hint: %s / %s", m.navigationTabs(), m.navigationFooter())
					}
					for _, root := range operatorRootLabels {
						if !strings.Contains(m.operatorTabs(size[0]-4), root) {
							t.Fatalf("root %s hidden: %s", root, m.operatorTabs(size[0]-4))
						}
					}
					view := m.View()
					if !strings.Contains(view, "▌ ") || !strings.Contains(view, m.l1RootLabel()+" › "+m.l1SubviewLabel()) {
						t.Fatalf("current peer invisible: %s", view)
					}
				}
				m = navigationRune243(m, "[")
				if m.journey != sections[len(sections)-1].Journey || !m.railFocused {
					t.Fatal("reverse wrap failed")
				}
				nextRoot := (operatorRoot(start) + 1) % len(operatorRoots)
				m = navigationRune243(m, fmt.Sprint(nextRoot+1))
				if m.journey != operatorRoots[nextRoot] || !m.railFocused {
					t.Fatal("digit root shortcut changed meaning")
				}
			})
		}
	}
}

func TestNavigation256PeerPositionAndTicketCustody(t *testing.T) {
	m := operatorModel{ctx: context.Background(), journey: "queue", focus: 1, row: 2, scroll: 1}
	m.queue.Rows = []api.OperatorQueueRow{{Summary: "queue-only"}, {Summary: "second"}, {Summary: "third"}}
	m.acceptPageSelection(m.ticket())
	old := m.ticket()
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyTab})
	m = navigationRune243(m, "]")
	next, _ := m.Update(operatorLoaded{Ticket: old, Data: api.OperatorPage[api.OperatorQueueRow]{Rows: []api.OperatorQueueRow{{RowID: "stale", Summary: "STALE RESPONSE"}}}})
	m = next.(operatorModel)
	if len(m.queue.Rows) != 3 {
		t.Fatal("stale response replaced retained queue")
	}
	if m.current(old) || strings.Contains(strings.Join(m.rowLines(), " "), "queue-only") {
		t.Fatal("old peer read/rows admitted")
	}
	m.row, m.scroll = 3, 2
	m = navigationRune243(m, "[")
	if m.row != 2 || m.scroll != 1 || !m.railFocused {
		t.Fatalf("queue selection lost: %d/%d", m.row, m.scroll)
	}
	m.row, m.scroll = 3, 2
	m = navigationRune243(m, "]")
	if m.row != 3 || m.scroll != 2 || !m.railFocused {
		t.Fatal("audit selection lost")
	}
}

func TestNavigation256RowContextDoesNotLeakAcrossPeers(t *testing.T) {
	m := operatorModel{ctx: context.Background(), journey: "inbox", focus: 1, width: 80, height: 24}
	m.inbox.Rows = []api.OperatorInboxRow{{Summary: "PRIVATE ROW CONTEXT"}}
	m.acceptPageSelection(m.ticket())
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEnter})
	if m.navigationLevel() != 2 || m.navigationItem == "" {
		t.Fatal("row inspection failed")
	}
	if strings.Contains(m.navigationBreadcrumb(), "PRIVATE ROW CONTEXT") {
		t.Fatal("row in breadcrumb")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyRight})
	if m.journey != "inbox" || m.navigationLevel() != 2 {
		t.Fatal("L2 escaped to L1 sibling")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyEsc})
	if m.journey != "inbox" || m.navigationLevel() != 1 {
		t.Fatal("parent lost")
	}
	m = navigationKey243(m, tea.KeyMsg{Type: tea.KeyTab})
	m = navigationRune243(m, "]")
	if m.journey != "queue" || m.navigationItem != "" || m.navigationItemID != "" || strings.Contains(m.View(), "PRIVATE ROW CONTEXT") {
		t.Fatal("previous peer row leaked")
	}
	m.navigationTaskOpen = true
	m = navigationRune243(m, "]")
	if m.journey != "queue" || m.navigationLevel() != 3 {
		t.Fatal("bracket escaped task scope")
	}
}
