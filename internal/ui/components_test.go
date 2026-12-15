package ui

import (
	"fmt"
	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/exp/teatest"
	"strings"
	"testing"
	"time"
)

type shellModel struct{ width, height int }

func (m shellModel) Init() tea.Cmd { return nil }
func (m shellModel) Update(msg tea.Msg) (tea.Model, tea.Cmd) {
	if size, ok := msg.(tea.WindowSizeMsg); ok {
		m.width, m.height = size.Width, size.Height
		return m, tea.Quit
	}
	return m, nil
}
func (m shellModel) View() string {
	return (Shell{Width: m.width, Height: m.height, Theme: Theme{Mono: true}}).Render(Screen{Header: "Service Lasso", Breadcrumb: "L1 · Fleet", Tabs: []string{"[1 Stack]  2 Fleet"}, Body: []string{"Runtime observation"}, ContextFooter: []string{"Enter Inspect"}, GlobalFooter: []string{"q Quit"}})
}
func TestVendoredTeaCompatibility(t *testing.T) {
	tm := teatest.NewTestModel(t, shellModel{80, 24}, teatest.WithInitialTermSize(80, 24))
	final := tm.FinalModel(t, teatest.WithFinalTimeout(time.Second))
	if final.(shellModel).width != 80 {
		t.Fatal("size not applied through vendored Tea")
	}
}
func TestComponentsBoundsStatesAndVirtualSelection(t *testing.T) {
	for _, width := range []int{80, 100, 120, 160, 220} {
		for _, ascii := range []bool{false, true} {
			theme := Theme{Mono: true, ASCII: ascii}
			rows := [][]string{}
			for i := 0; i < 100; i++ {
				rows = append(rows, []string{fmt.Sprint(i), strings.Repeat("界", 100)})
			}
			for _, state := range []string{"loading", "empty", "stale", "error", "success"} {
				table := Table{Columns: []Column{{"ID", 8}, {"VALUE", width - 12}}, Rows: rows, Selected: 99, Width: width - 2, Height: 10, Theme: theme}
				switch state {
				case "loading":
					table.Loading = true
				case "empty":
					table.Rows = nil
				case "stale":
					table.Stale = true
				case "error":
					table.Error = "Source unavailable"
				}
				lines := table.Render()
				if len(lines) > 10 {
					t.Fatal("table height overflow")
				}
				if state != "empty" && !strings.Contains(strings.Join(lines, "\n"), "> 99") {
					t.Fatal("selected virtual row hidden")
				}
				panel := (Panel{Title: "Observations", Lines: lines, Width: width, Height: 14, Theme: theme}).Render()
				for _, line := range panel {
					if ansi.StringWidth(line) != width {
						t.Fatalf("panel width %d: %q", width, line)
					}
				}
				if ascii && strings.ContainsAny(strings.Join(panel, ""), "╭╮╰╯│─") {
					t.Fatal("ASCII panel used Unicode border")
				}
			}
		}
	}
}
func TestTabsKeepEveryLabel(t *testing.T) {
	labels := []string{"o Overview", "a Actions", "l Logs", "c Config", "s Setup", "u Updates", "t Terminal", "R Recovery", "d Remove", "B Dependencies", "D Endpoints", "v Variables"}
	for _, width := range []int{20, 80, 120} {
		rows := Tabs(labels, 4, width)
		joined := strings.Join(rows, " ")
		for _, label := range labels {
			if !strings.Contains(joined, label) {
				t.Fatalf("lost %q at %d: %s", label, width, joined)
			}
		}
		if strings.Contains(joined, "…") {
			t.Fatal("truncated key hint")
		}
	}
}
func TestThemeAndSecretInput(t *testing.T) {
	for _, state := range []string{"running", "available", "degraded", "stopped", "failed"} {
		if !strings.Contains(Badge(state, Theme{Mono: true}), state) {
			t.Fatal("color-only state")
		}
	}
	if strings.Contains(TextInput("Token", "never-render-this", 80, true), "never-render-this") {
		t.Fatal("secret input rendered")
	}
	for _, size := range [][3]int{{79, 24, 0}, {80, 23, 0}, {80, 24, 80}, {100, 24, 100}, {120, 36, 120}, {160, 40, 160}} {
		if Breakpoint(size[0], size[1]) != size[2] {
			t.Fatal("breakpoint mismatch")
		}
	}
}

func TestRetainedBodyUsesExplicitObservationState(t *testing.T) {
	theme := Theme{Bg: "#000000", Text: "#FFFFFF", Muted: "#777777"}
	// The hook is typed; merely saying stale in literal content cannot activate it.
	current := Screen{Body: []string{"literal stale word"}, BodyState: ObservationCurrent}
	retained := current
	retained.BodyState = ObservationRetained
	if current.BodyState == retained.BodyState {
		t.Fatal("state fixture invalid")
	}
	for _, screen := range []Screen{current, retained} {
		view := (Shell{Width: 80, Height: 24, Theme: theme}).Render(screen)
		if !strings.Contains(ansi.Strip(view), "literal stale word") {
			t.Fatal("retention changed literal content")
		}
	}
}

func TestTableSortKeepsSelectedSourceIdentity(t *testing.T) {
	rows := [][]string{{"zeta", "selected"}, {"alpha", "first"}, {"beta", "second"}}
	table := Table{Columns: []Column{{"NAME", 12}, {"VALUE", 12}}, Rows: rows, Selected: 0, Sort: "NAME", Height: 3, Width: 30, Theme: Theme{Mono: true}}
	out := strings.Join(table.Render(), "\n")
	if !strings.Contains(out, "> zeta") || strings.Index(out, "beta") > strings.Index(out, "> zeta") {
		t.Fatal("sort lost selected source identity")
	}
	if rows[0][0] != "zeta" {
		t.Fatal("sort mutated owner rows")
	}
	table.Descending = true
	if !strings.Contains(strings.Join(table.Render(), "\n"), "> zeta") {
		t.Fatal("reverse sort lost selected row")
	}
	for height := 0; height <= 3; height++ {
		table.Height = height
		table.Loading = true
		table.Stale = true
		table.Error = "Source unavailable"
		if len(table.Render()) > height {
			t.Fatal("table overflowed state budget")
		}
	}
}
